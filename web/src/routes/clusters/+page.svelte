<script lang="ts">
	import {
		Archive,
		CopyCheck,
		MessageSquare,
		Network,
		Pencil,
		Play,
		Plus,
		RotateCw,
		Square,
		Trash2
	} from '@lucide/svelte';
	import { toast } from 'svelte-sonner';
	import { api } from '$lib/api/client';
	import type { Cluster, Server } from '$lib/api/types';
	import { can } from '$lib/auth.svelte';
	import ClusterDialog from '$lib/components/cluster/cluster-dialog.svelte';
	import MessageDialog from '$lib/components/cluster/message-dialog.svelte';
	import SameSettings from '$lib/components/cluster/same-settings.svelte';
	import TransferRules from '$lib/components/cluster/transfer-rules.svelte';
	import Empty from '$lib/components/empty.svelte';
	import Page from '$lib/components/page.svelte';
	import PageHeader from '$lib/components/page-header.svelte';
	import Section from '$lib/components/section.svelte';
	import MapArt from '$lib/components/map-art.svelte';
	import StatusBadge from '$lib/components/status-badge.svelte';
	import { Button } from '$lib/components/ui/button';
	import WarnDialog from '$lib/components/warn-dialog.svelte';
	import { confirm } from '$lib/confirm.svelte';
	import { bytes } from '$lib/format';
	import { t } from '$lib/i18n';
	import { attempt, live, mapName, running } from '$lib/live.svelte';

	/** An average map without players. */
	const NEEDED = 11 * 1024 ** 3;

	let sizes = $state<Record<string, number>>({});
	let editing = $state<{ cluster: Cluster | null } | null>(null);
	let asking = $state<{ cluster: Cluster; action: 'stop' | 'restart' } | null>(null);

	let telling = $state<Cluster | null>(null);
	let copying = $state<Cluster | null>(null);

	const members = (cluster: Cluster) =>
		live.servers.filter((server) => server.cluster === cluster.id);
	const isUp = (server: Server) => ['running', 'starting'].includes(server.phase);
	const playing = (cluster: Cluster) =>
		members(cluster).reduce((sum, server) => sum + server.players.length, 0);
	/** The ones an action applies to. */
	const targets = (cluster: Cluster, action: 'start' | 'stop' | 'restart') =>
		members(cluster).filter(
			(server) =>
				can('servers.power', server.id) &&
				!running(server.id) &&
				isUp(server) === (action !== 'start')
		);

	$effect(() => {
		// Again when clusters appear or go.
		void live.clusters.length;
		void attempt(async () => {
			const list = await api.get<(Cluster & { size: number })[]>('/clusters');
			sizes = Object.fromEntries(list.map((cluster) => [cluster.id, cluster.size]));
		});
	});

	async function send(cluster: Cluster, action: 'start' | 'stop' | 'restart', minutes = 0) {
		for (const server of targets(cluster, action)) {
			await attempt(() => api.post(`/servers/${server.id}/${action}`, { minutes }));
		}
	}

	async function start(cluster: Cluster) {
		const free = live.game?.memory_free ?? 0;
		if (free < NEEDED * targets(cluster, 'start').length) {
			const yes = await confirm({
				title: t('clusters.start_all'),
				text: t('clusters.memory', { free: bytes(free) }),
				action: t('clusters.start_all')
			});
			if (!yes) return;
		}
		await send(cluster, 'start');
	}

	const open = (cluster: Cluster) =>
		members(cluster).filter(
			(server) => server.phase === 'running' && can('console.command', server.id)
		);
	const savable = (cluster: Cluster) =>
		members(cluster).filter((server) => can('backups.create', server.id) && !running(server.id));
	const editable = (cluster: Cluster) =>
		members(cluster).filter((server) => can('config.edit', server.id));

	/** The same request to several servers. */
	async function each(servers: Server[], path: string, body: unknown, done: string) {
		let fine = true;
		for (const server of servers) {
			fine = (await attempt(() => api.post(`/servers/${server.id}/${path}`, body))) && fine;
		}
		if (fine) toast.success(done);
	}

	async function remove(cluster: Cluster) {
		const yes = await confirm({
			title: t('clusters.delete_title', { name: cluster.name }),
			text: t('clusters.delete_text'),
			action: t('clusters.delete'),
			danger: true
		});
		if (yes) await attempt(() => api.delete(`/clusters/${cluster.id}`));
	}
</script>

<Page>
	<PageHeader icon={Network} title={t('clusters.title')} subtitle={t('clusters.subtitle')}>
		{#snippet actions()}
			{#if can('clusters.edit') && live.clusters.length > 0}
				<Button onclick={() => (editing = { cluster: null })}><Plus />{t('clusters.new')}</Button>
			{/if}
		{/snippet}
	</PageHeader>

	{#each live.clusters as cluster (cluster.id)}
		<Section icon={Network} title={cluster.name}>
			{#snippet actions()}
				{#if can('clusters.edit')}
					<Button
						variant="ghost"
						size="icon"
						title={t('clusters.edit')}
						aria-label={t('clusters.edit')}
						onclick={() => (editing = { cluster })}
					>
						<Pencil />
					</Button>
					<Button
						variant="ghost"
						size="icon"
						disabled={members(cluster).some((server) => server.phase !== 'stopped')}
						title={t('clusters.delete')}
						aria-label={t('clusters.delete')}
						onclick={() => remove(cluster)}
					>
						<Trash2 />
					</Button>
				{/if}
			{/snippet}
			<div class="grid gap-6 lg:grid-cols-2">
				<div class="space-y-4">
					<ul class="divide-y rounded-lg border">
						{#each members(cluster) as server (server.id)}
							<li class="flex items-center gap-3 p-3">
								<div class="h-10 w-14 shrink-0 overflow-hidden rounded-md">
									<MapArt map={server.map} />
								</div>
								<a href="/servers/{server.id}" class="min-w-0 flex-1 hover:underline">
									<span class="block truncate font-medium">{server.name}</span>
									<span class="block truncate text-xs text-muted-foreground">
										{mapName(server.map)} · {server.players.length} / {server.max_players}
									</span>
								</a>
								<StatusBadge phase={server.phase} />
							</li>
						{:else}
							<li class="p-3 text-sm text-muted-foreground">{t('clusters.empty')}</li>
						{/each}
					</ul>
					<div class="flex flex-wrap gap-2">
						<Button
							size="sm"
							class="bg-green-600 text-white hover:bg-green-700"
							disabled={targets(cluster, 'start').length === 0}
							onclick={() => start(cluster)}
						>
							<Play />{t('clusters.start_all')}
						</Button>
						<Button
							size="sm"
							variant="outline"
							disabled={targets(cluster, 'restart').length === 0}
							onclick={() => (asking = { cluster, action: 'restart' })}
						>
							<RotateCw />{t('clusters.restart_all')}
						</Button>
						<Button
							size="sm"
							variant="outline"
							disabled={targets(cluster, 'stop').length === 0}
							onclick={() => (asking = { cluster, action: 'stop' })}
						>
							<Square />{t('clusters.stop_all')}
						</Button>
						<Button
							size="sm"
							variant="outline"
							disabled={open(cluster).length === 0}
							onclick={() => (telling = cluster)}
						>
							<MessageSquare />{t('clusters.message')}
						</Button>
						<Button
							size="sm"
							variant="outline"
							disabled={savable(cluster).length === 0}
							onclick={() =>
								each(savable(cluster), 'backups', { note: cluster.name }, t('clusters.backing_up'))}
						>
							<Archive />{t('clusters.backup_all')}
						</Button>
						<Button
							size="sm"
							variant="outline"
							disabled={editable(cluster).length < 2}
							onclick={() => (copying = cluster)}
						>
							<CopyCheck />{t('clusters.same')}
						</Button>
					</div>
					<p class="text-xs text-muted-foreground" title={t('clusters.waiting_help')}>
						{t('clusters.waiting', { size: bytes(sizes[cluster.id] ?? 0) })}.
						{t('clusters.waiting_help')}
					</p>
				</div>
				{#if members(cluster).length > 0 && members(cluster).every( (server) => can('config.view', server.id) )}
					{#key members(cluster)
						.map((server) => server.id)
						.join()}
						<TransferRules servers={members(cluster).map((server) => server.id)} />
					{/key}
				{/if}
			</div>
		</Section>
	{:else}
		{#if live.ready}
			<Empty icon={Network} title={t('clusters.none')} text={t('clusters.none_text')}>
				{#if can('clusters.edit')}
					<Button onclick={() => (editing = { cluster: null })}><Plus />{t('clusters.new')}</Button>
				{/if}
			</Empty>
		{/if}
	{/each}
</Page>

{#if editing}<ClusterDialog cluster={editing.cluster} onclose={() => (editing = null)} />{/if}
{#if telling}
	{@const servers = open(telling)}
	<MessageDialog
		onclose={() => (telling = null)}
		onsend={(text) =>
			each(servers, 'command', { command: `ServerChat ${text}` }, t('clusters.message_sent'))}
	/>
{/if}
{#if copying}<SameSettings servers={editable(copying)} onclose={() => (copying = null)} />{/if}
{#if asking}
	{@const { cluster, action } = asking}
	<WarnDialog
		title={t(`clusters.${action}_title`, { name: cluster.name })}
		text={t('power.players_online', { count: playing(cluster) })}
		action={t(`power.${action}`)}
		onclose={() => (asking = null)}
		onaccept={(minutes) => send(cluster, action, minutes)}
	/>
{/if}
