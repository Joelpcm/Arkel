<script lang="ts">
	import { PartyPopper, Trees, TriangleAlert, RotateCw } from '@lucide/svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { can } from '$lib/auth.svelte';
	import { clock } from '$lib/clock.svelte';
	import Empty from '$lib/components/empty.svelte';
	import OperationBar from '$lib/components/operation-bar.svelte';
	import Page from '$lib/components/page.svelte';
	import PageHeader from '$lib/components/page-header.svelte';
	import PowerButtons from '$lib/components/power-buttons.svelte';
	import Backups from '$lib/components/server/backups.svelte';
	import Console from '$lib/components/server/console.svelte';
	import Events from '$lib/components/server/events.svelte';
	import Mods from '$lib/components/server/mods.svelte';
	import Options from '$lib/components/server/options.svelte';
	import People from '$lib/components/server/people.svelte';
	import Overview from '$lib/components/server/overview.svelte';
	import Settings from '$lib/components/server/settings.svelte';
	import Tasks from '$lib/components/server/tasks.svelte';
	import { failureText } from '$lib/components/status';
	import StatusBadge from '$lib/components/status-badge.svelte';
	import { tick } from 'svelte';
	import * as Tabs from '$lib/components/ui/tabs';
	import { language, t } from '$lib/i18n';
	import { live, mapName, running } from '$lib/live.svelte';

	let id = $derived(page.params.id!);
	let server = $derived(live.servers.find((other) => other.id === id));
	let operation = $derived(running(id));
	let tabs = $derived(
		[
			{ id: 'overview', label: t('server.overview'), show: true },
			{ id: 'console', label: t('server.console'), show: can('console.view', id) },
			{ id: 'players', label: t('server.players'), show: true },
			{ id: 'settings', label: t('server.settings'), show: can('config.view', id) },
			{ id: 'mods', label: t('server.mods'), show: true },
			{ id: 'backups', label: t('server.backups'), show: can('backups.view', id) },
			{ id: 'tasks', label: t('server.tasks'), show: can('tasks.view', id) },
			{ id: 'options', label: t('server.options'), show: true }
		].filter((other) => other.show)
	);
	// On a phone the chosen tab may be out of sight.
	$effect(() => {
		void tab;
		void tick().then(() =>
			document
				.querySelector('[role=tab][data-state=active]')
				?.scrollIntoView({ block: 'nearest', inline: 'center' })
		);
	});
	let tab = $derived(
		tabs.find((other) => other.id === page.url.searchParams.get('tab'))?.id ?? 'overview'
	);
</script>

<Page>
	{#if server}
		<PageHeader icon={Trees} title={server.name} subtitle={mapName(server.map)}>
			{#snippet actions()}
				<StatusBadge phase={server.phase} />
				<PowerButtons {server} />
			{/snippet}
		</PageHeader>

		{#if operation}<OperationBar {operation} />{/if}
		{#if server.failure && !operation}
			<p
				class="flex items-center gap-3 rounded-xl border border-red-500/40 bg-red-500/10 p-4 text-sm"
				role="alert"
			>
				<TriangleAlert class="h-5 w-5 shrink-0 text-red-500" />{failureText(server, clock.now)}
			</p>
		{/if}
		{#if server.needs_restart && !operation}
			<p
				class="flex items-center gap-3 rounded-xl border border-amber-500/40 bg-amber-500/10 p-4 text-sm"
				role="status"
			>
				<RotateCw class="h-5 w-5 shrink-0 text-amber-500" />{t('server.needs_restart_text')}
			</p>
		{/if}

		{#if server.events.length > 0}
			<p
				class="flex items-center gap-3 rounded-xl border border-teal-500/40 bg-teal-500/10 p-4 text-sm"
				role="status"
			>
				<PartyPopper class="h-5 w-5 shrink-0 text-teal-500" />{t('events.active_now', {
					names: new Intl.ListFormat(language.current).format(server.events)
				})}
			</p>
		{/if}

		<Tabs.Root
			value={tab}
			onValueChange={(value) => goto(`?tab=${value}`, { keepFocus: true, noScroll: true })}
		>
			<div class="-mx-4 overflow-x-auto px-4 sm:mx-0 sm:px-0">
				<Tabs.List>
					{#each tabs as item (item.id)}
						<Tabs.Trigger value={item.id}>{item.label}</Tabs.Trigger>
					{/each}
				</Tabs.List>
			</div>
			<div class="pt-4">
				{#key server.id}
					{#if tab === 'options'}<Options {server} />{:else if tab === 'settings'}<Settings
							{server}
						/>{:else if tab === 'console'}<Console {server} />{:else if tab === 'backups'}<Backups
							{server}
						/>{:else if tab === 'players'}<People {server} />{:else if tab === 'mods'}<Mods
							{server}
						/>{:else if tab === 'tasks'}<div class="space-y-6">
							<Tasks {server} />
							<Events {server} />
						</div>{:else}<Overview {server} />{/if}
				{/key}
			</div>
		</Tabs.Root>
	{:else if live.ready}
		<Empty icon={Trees} title={t('error.not_found')} text={t('server.missing')} />
	{/if}
</Page>
