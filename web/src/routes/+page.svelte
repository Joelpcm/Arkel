<script lang="ts">
	import {
		Activity,
		CircleCheck,
		CircleMinus,
		CircleX,
		LoaderCircle,
		Plus,
		Server
	} from '@lucide/svelte';
	import { can } from '$lib/auth.svelte';
	import { clock } from '$lib/clock.svelte';
	import Empty from '$lib/components/empty.svelte';
	import GameSection from '$lib/components/game-section.svelte';
	import Machine from '$lib/components/machine.svelte';
	import OperationBar from '$lib/components/operation-bar.svelte';
	import Page from '$lib/components/page.svelte';
	import PageHeader from '$lib/components/page-header.svelte';
	import Section from '$lib/components/section.svelte';
	import ServerCard from '$lib/components/server-card.svelte';
	import { Button } from '$lib/components/ui/button';
	import Welcome from '$lib/components/welcome.svelte';
	import { ago } from '$lib/format';
	import { maybe, t } from '$lib/i18n';
	import { live, reason, running } from '$lib/live.svelte';

	let all = $derived(live.servers.length);
	let up = $derived(live.servers.filter((server) => server.phase === 'running').length);
	let players = $derived(live.servers.reduce((sum, server) => sum + server.players.length, 0));
	/** How everything is, in a sentence. */
	let title = $derived(
		!all
			? t('nav.dashboard')
			: all === 1
				? t(up ? 'dashboard.one_up' : 'dashboard.one_down')
				: up === all
					? t('dashboard.all_up', { count: all })
					: t(up ? 'dashboard.some_up' : 'dashboard.none_up', { up, count: all })
	);
	let inside = $derived(
		!up
			? t('app.tagline')
			: players
				? t(players === 1 ? 'dashboard.inside_one' : 'dashboard.inside', { count: players })
				: t('dashboard.inside_none')
	);
	let activity = $derived([...live.operations].reverse().slice(0, 8));
	let shared = $derived(running(null));
	const nameOf = (id: string | null) => live.servers.find((server) => server.id === id)?.name;
</script>

<Page>
	<PageHeader {title} subtitle={inside}>
		{#snippet actions()}
			{#if can('servers.create')}
				<Button href="/servers/new"><Plus />{t('nav.new_server')}</Button>
			{/if}
		{/snippet}
	</PageHeader>

	{#if live.ready}
		{#if shared}<OperationBar operation={shared} />{/if}

		{#if live.servers.length === 0}
			{#if can('servers.create')}
				<Welcome />
			{:else}
				<Empty icon={Server} title={t('servers.none')} text={t('servers.none_visible')} />
			{/if}
		{:else}
			<div class="grid gap-6 xl:grid-cols-[minmax(0,1fr)_22rem]">
				<div class="space-y-6">
					<div class="grid gap-4 sm:gap-6 md:grid-cols-2">
						{#each live.servers as server, index (server.id)}
							<!-- With an odd number, the first one takes the whole row. -->
							{@const wide = index === 0 && all % 2 === 1}
							<div class={wide ? 'md:col-span-2' : ''}><ServerCard {server} {wide} /></div>
						{/each}
					</div>
					{#if activity.length}
						<Section icon={Activity} title={t('dashboard.activity')}>
							<ul class="space-y-3">
								{#each activity as operation (operation.id)}
									<li class="flex gap-3 text-sm">
										{#if operation.status === 'running'}
											<LoaderCircle class="mt-0.5 h-4 w-4 shrink-0 animate-spin text-primary" />
										{:else if operation.status === 'done'}
											<CircleCheck class="mt-0.5 h-4 w-4 shrink-0 text-ok" />
										{:else if operation.status === 'cancelled'}
											<CircleMinus class="mt-0.5 h-4 w-4 shrink-0 text-muted-foreground" />
										{:else}
											<CircleX class="mt-0.5 h-4 w-4 shrink-0 text-danger" />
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
												<p class="text-xs text-danger">{reason(operation)}</p>
											{/if}
										</div>
									</li>
								{/each}
							</ul>
						</Section>
					{/if}
				</div>
				<div class="space-y-6">
					<Machine />
					<GameSection />
				</div>
			</div>
		{/if}
	{/if}
</Page>
