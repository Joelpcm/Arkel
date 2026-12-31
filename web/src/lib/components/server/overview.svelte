<script lang="ts">
	import { Clock, Cpu, Info, MemoryStick, Users, Wifi } from '@lucide/svelte';
	import type { Server } from '$lib/api/types';
	import Section from '$lib/components/section.svelte';
	import StatCard from '$lib/components/stat-card.svelte';
	import WayMap from '$lib/components/way-map.svelte';
	import Usage from './usage.svelte';
	import Players from './players.svelte';
	import { cores } from './choices';
	import { room, share as cpuShare } from '$lib/cores';
	import { clock } from '$lib/clock.svelte';
	import { ago, bytes, date, duration, percent } from '$lib/format';
	import { language, t } from '$lib/i18n';
	import { clusterName, live, mapName } from '$lib/live.svelte';

	let { server }: { server: Server } = $props();
	let limit = $derived(server.memory_mb * 1024 ** 2);
	let share = $derived(
		server.memory === null ? 0 : (100 * server.memory) / (limit || live.game?.memory_total || 1)
	);
	/** Of what it may use: its limit, or every core. */
	let cpus = $derived(live.game?.cpus ?? 1);
	let busy = $derived(server.cpu === null ? 0 : cpuShare(server.cpu, server.cpu_limit, cpus));
	let smooth = $derived(
		server.fps === null ? null : server.fps >= 25 ? 'good' : server.fps >= 15 ? 'fair' : 'bad'
	) as 'good' | 'fair' | 'bad' | null;
	let details = $derived([
		[t('server.map'), mapName(server.map)],
		...(server.cluster ? [[t('clusters.one'), clusterName(server.cluster) ?? '—']] : []),
		[t('server.port'), `${server.game_port} UDP`],
		[t('server.version'), server.version ?? '—'],
		[t('server.fps'), server.fps === null ? '—' : t('fps.value', { value: server.fps })],
		[t('server.last_save'), server.saved_at ? ago(server.saved_at, clock.now) : '—'],
		[t('server.created'), date(server.created_at)]
	]);
</script>

<div class="grid items-start gap-6 xl:grid-cols-[minmax(0,1fr)_22rem]">
	<div class="min-w-0 space-y-6">
		<Players {server} />
		<div class="grid grid-cols-2 gap-3 sm:gap-4 2xl:grid-cols-4">
			<StatCard
				icon={Clock}
				label={t('server.uptime')}
				value={server.started_at ? duration(clock.now - server.started_at) : '—'}
				detail={server.started_at === null
					? undefined
					: server.ready_at
						? t('server.up_since', { date: date(server.started_at) })
						: t('server.not_ready')}
				tone={server.phase === 'running' ? 'green' : server.started_at ? 'amber' : 'gray'}
			/>
			<StatCard
				icon={Users}
				label={t('server.players')}
				value="{server.players.length} / {server.max_players}"
				meter={(100 * server.players.length) / server.max_players}
				tone="blue"
			/>
			<StatCard
				icon={Cpu}
				label={t('server.cpu')}
				value={server.cpu === null ? '—' : percent(busy)}
				meter={busy}
				detail={t(server.cpu_limit ? 'server.cpu_used_limit' : 'server.cpu_used', {
					used: ((server.cpu ?? 0) / 100).toLocaleString(language.current, {
						maximumFractionDigits: 1
					}),
					room: cores(room(server.cpu_limit, cpus))
				})}
				tone={busy > 90 ? 'red' : busy > 75 ? 'amber' : 'teal'}
			/>
			<StatCard
				icon={MemoryStick}
				label={t('server.memory')}
				value={server.memory === null ? '—' : bytes(server.memory)}
				meter={share}
				detail={limit
					? t('server.memory_limit', { limit: bytes(limit) })
					: t('server.memory_no_limit')}
				tone={share > 90 ? 'red' : share > 75 ? 'amber' : 'teal'}
			/>
		</div>
		<WayMap {server} />
		<Usage {server} />
	</div>
	<div class="space-y-6">
		<Section icon={Wifi} title={t('server.connect')}>
			<p class="text-sm text-muted-foreground">
				{t('server.connect_text', { name: server.name, port: server.game_port })}
			</p>
		</Section>
		<Section icon={Info} title={t('server.details')}>
			<dl class="space-y-2 text-sm">
				{#each details as [label, value] (label)}
					<div class="flex justify-between gap-4">
						<dt class="text-muted-foreground">{label}</dt>
						<dd class="truncate font-medium">{value}</dd>
					</div>
				{/each}
			</dl>
			{#if smooth}
				<p
					class="mt-4 rounded-lg border p-3 text-sm {smooth === 'good'
						? 'text-muted-foreground'
						: 'border-warn/40 bg-warn/10 text-warn'}"
				>
					<span class="font-medium">{t(`fps.${smooth}`)}</span>
					{t(`fps.${smooth}_text`)}
				</p>
			{/if}
		</Section>
	</div>
</div>
