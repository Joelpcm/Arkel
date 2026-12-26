<script lang="ts">
	import { Clock, Cpu, Info, MemoryStick, Users, Wifi } from '@lucide/svelte';
	import type { Server } from '$lib/api/types';
	import CopyButton from '$lib/components/copy-button.svelte';
	import Section from '$lib/components/section.svelte';
	import StatCard from '$lib/components/stat-card.svelte';
	import { clock } from '$lib/clock.svelte';
	import { ago, bytes, date, duration, percent } from '$lib/format';
	import { t } from '$lib/i18n';
	import { live, mapName } from '$lib/live.svelte';

	let { server }: { server: Server } = $props();
	let limit = $derived(server.memory_mb * 1024 ** 2);
	let share = $derived(
		server.memory === null ? 0 : (100 * server.memory) / (limit || live.game?.memory_total || 1)
	);
</script>

<div class="space-y-6">
	<div class="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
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
			value={server.cpu === null ? '—' : percent(server.cpu)}
			detail={t('server.cpu_detail')}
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
	<div class="grid gap-6 lg:grid-cols-2">
		<Section icon={Users} title={t('server.online')}>
			<ul class="divide-y">
				{#each server.players as player (player.id)}
					<li class="flex items-center gap-3 py-2">
						<span class="h-2 w-2 shrink-0 rounded-full bg-green-500"></span>
						<span class="min-w-0 flex-1 truncate font-medium">{player.name}</span>
						<span class="hidden truncate font-mono text-xs text-muted-foreground sm:block">
							{player.id}
						</span>
						<CopyButton text={player.id} />
					</li>
				{:else}
					<li class="py-6 text-center text-sm text-muted-foreground">{t('server.nobody')}</li>
				{/each}
			</ul>
		</Section>
		<div class="space-y-6">
			<Section icon={Info} title={t('server.details')}>
				<dl class="space-y-2 text-sm">
					{#each [[t('server.map'), mapName(server.map)], [t('server.port'), `${server.game_port} UDP`], [t('server.version'), server.version ?? '—'], [t('server.last_save'), server.saved_at ? ago(server.saved_at, clock.now) : '—'], [t('server.created'), date(server.created_at)]] as [label, value] (label)}
						<div class="flex justify-between gap-4">
							<dt class="text-muted-foreground">{label}</dt>
							<dd class="truncate font-medium">{value}</dd>
						</div>
					{/each}
				</dl>
			</Section>
			<Section icon={Wifi} title={t('server.connect')}>
				<p class="text-sm text-muted-foreground">
					{t('server.connect_text', { name: server.name, port: server.game_port })}
				</p>
			</Section>
		</div>
	</div>
</div>
