<script lang="ts">
	import {
		Activity,
		CircleCheck,
		CircleMinus,
		CircleX,
		HardDrive,
		House,
		LoaderCircle,
		MemoryStick,
		Plus,
		Server,
		Users
	} from '@lucide/svelte';
	import { can } from '$lib/auth.svelte';
	import { clock } from '$lib/clock.svelte';
	import Cores from '$lib/components/cores.svelte';
	import Empty from '$lib/components/empty.svelte';
	import GameSection from '$lib/components/game-section.svelte';
	import OperationBar from '$lib/components/operation-bar.svelte';
	import Page from '$lib/components/page.svelte';
	import PageHeader from '$lib/components/page-header.svelte';
	import Section from '$lib/components/section.svelte';
	import ServerCard from '$lib/components/server-card.svelte';
	import StatCard from '$lib/components/stat-card.svelte';
	import { Button } from '$lib/components/ui/button';
	import Welcome from '$lib/components/welcome.svelte';
	import { ago, bytes } from '$lib/format';
	import { maybe, t } from '$lib/i18n';
	import { live, reason, running } from '$lib/live.svelte';

	let up = $derived(live.servers.filter((server) => server.phase === 'running').length);
	let down = $derived(live.servers.filter((server) => server.phase === 'crashed').length);
	let players = $derived(live.servers.reduce((sum, server) => sum + server.players.length, 0));
	let places = $derived(live.servers.reduce((sum, server) => sum + server.max_players, 0));
	let game = $derived(live.game);
	let used = $derived(game?.memory_total ? 100 * (1 - game.memory_free / game.memory_total) : 0);
	let activity = $derived([...live.operations].reverse().slice(0, 8));
	let shared = $derived(running(null));
	const nameOf = (id: string | null) => live.servers.find((server) => server.id === id)?.name;
</script>

<Page>
	<PageHeader icon={House} title={t('nav.dashboard')} subtitle={t('app.tagline')}>
		{#snippet actions()}
			{#if can('servers.create')}
				<Button href="/servers/new"><Plus />{t('nav.new_server')}</Button>
			{/if}
		{/snippet}
	</PageHeader>

	{#if live.ready}
		<div class="grid grid-cols-2 gap-3 sm:gap-4 xl:grid-cols-4">
			<StatCard
				icon={Server}
				label={t('dashboard.running')}
				value="{up} / {live.servers.length}"
				detail={down ? t('dashboard.issues', { count: down }) : t('dashboard.all_well')}
				tone={down ? 'red' : 'green'}
			/>
			<StatCard
				icon={Users}
				label={t('dashboard.players')}
				value="{players} / {places}"
				meter={places ? (100 * players) / places : 0}
				tone="blue"
			/>
			{#if game}
				<StatCard
					icon={MemoryStick}
					label={t('dashboard.memory')}
					value={bytes(game.memory_total - game.memory_free)}
					meter={used}
					detail={t('dashboard.memory_detail', {
						free: bytes(game.memory_free),
						total: bytes(game.memory_total)
					})}
					tone={used > 90 ? 'red' : used > 75 ? 'amber' : 'teal'}
				/>
				<StatCard
					icon={HardDrive}
					label={t('dashboard.disk')}
					value={bytes(game.disk_free)}
					detail={t('dashboard.disk_detail')}
					tone={{ fine: 'teal', low: 'amber', critical: 'red' }[game.disk] as
						'teal' | 'amber' | 'red'}
					href={can('settings.manage') ? '/settings?view=disk' : undefined}
				/>
			{/if}
		</div>

		{#if shared}<OperationBar operation={shared} />{/if}

		{#if live.servers.length === 0}
			{#if can('servers.create')}
				<Welcome />
			{:else}
				<Empty icon={Server} title={t('servers.none')} text={t('servers.none_visible')} />
			{/if}
		{:else}
			<div class="grid gap-6 xl:grid-cols-3">
				<div class="grid content-start gap-6 md:grid-cols-2 xl:col-span-2">
					{#each live.servers as server (server.id)}<ServerCard {server} />{/each}
				</div>
				<div class="space-y-6">
					<Cores />
					<GameSection />
					{#if activity.length}
						<Section icon={Activity} title={t('dashboard.activity')}>
							<ul class="space-y-3">
								{#each activity as operation (operation.id)}
									<li class="flex gap-3 text-sm">
										{#if operation.status === 'running'}
											<LoaderCircle class="mt-0.5 h-4 w-4 shrink-0 animate-spin text-teal-500" />
										{:else if operation.status === 'done'}
											<CircleCheck class="mt-0.5 h-4 w-4 shrink-0 text-green-500" />
										{:else if operation.status === 'cancelled'}
											<CircleMinus class="mt-0.5 h-4 w-4 shrink-0 text-muted-foreground" />
										{:else}
											<CircleX class="mt-0.5 h-4 w-4 shrink-0 text-red-500" />
										{/if}
										<div class="min-w-0 flex-1">
											<p>{maybe(`operation.${operation.kind}`) ?? operation.kind}</p>
											<p class="text-xs text-muted-foreground">
												{#if nameOf(operation.server)}{nameOf(operation.server)} ·
												{/if}{ago(operation.started_at, clock.now)}
											</p>
											{#if operation.status === 'cancelled'}
												<p class="text-xs text-muted-foreground">{t('operation.cancelled')}</p>
											{:else if operation.error}
												<p class="text-xs text-red-600 dark:text-red-400">{reason(operation)}</p>
											{/if}
										</div>
									</li>
								{/each}
							</ul>
						</Section>
					{/if}
				</div>
			</div>
		{/if}
	{/if}
</Page>
