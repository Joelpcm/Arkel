<script lang="ts">
	import { PartyPopper, Trees, TriangleAlert, RotateCw } from '@lucide/svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { can } from '$lib/auth.svelte';
	import { clock } from '$lib/clock.svelte';
	import Empty from '$lib/components/empty.svelte';
	import OperationBar from '$lib/components/operation-bar.svelte';
	import Page from '$lib/components/page.svelte';
	import Pick from '$lib/components/pick.svelte';
	import Announcements from '$lib/components/server/announcements.svelte';
	import Backups from '$lib/components/server/backups.svelte';
	import Care from '$lib/components/server/care.svelte';
	import Census from '$lib/components/server/census.svelte';
	import Chat from '$lib/components/server/chat.svelte';
	import Console from '$lib/components/server/console.svelte';
	import Events from '$lib/components/server/events.svelte';
	import Greeting from '$lib/components/server/greeting.svelte';
	import Replies from '$lib/components/server/replies.svelte';
	import PlaySummary from '$lib/components/server/play-summary.svelte';
	import Header from '$lib/components/server/header.svelte';
	import Mods from '$lib/components/server/mods.svelte';
	import People from '$lib/components/server/people.svelte';
	import Overview from '$lib/components/server/overview.svelte';
	import Settings from '$lib/components/server/settings.svelte';
	import Tasks from '$lib/components/server/tasks.svelte';
	import Tribes from '$lib/components/server/tribes.svelte';
	import { failureText } from '$lib/components/status';
	import { tick } from 'svelte';
	import * as Tabs from '$lib/components/ui/tabs';
	import { language, t } from '$lib/i18n';
	import { live, running, unread } from '$lib/live.svelte';

	let id = $derived(page.params.id!);
	let server = $derived(live.servers.find((other) => other.id === id));
	let operation = $derived(running(id));
	let tabs = $derived(
		[
			{ id: 'overview', label: t('server.overview'), show: true },
			{ id: 'console', label: t('server.console'), show: can('console.view', id) },
			{ id: 'chat', label: t('server.chat'), show: can('console.view', id) },
			{ id: 'players', label: t('server.players'), show: true },
			{ id: 'tribes', label: t('server.tribes'), show: can('console.view', id) },
			{ id: 'census', label: t('server.census'), show: can('console.view', id) },
			{ id: 'settings', label: t('server.settings'), show: true },
			{ id: 'mods', label: t('server.mods'), show: true },
			{ id: 'backups', label: t('server.backups'), show: can('backups.view', id) },
			{ id: 'tasks', label: t('server.events_tasks'), show: can('tasks.view', id) }
		].filter((other) => other.show)
	);
	/** Tabs with only a line under the chosen one. */
	const LINE =
		'h-10 flex-none rounded-none border-0 border-b-2 border-transparent px-3 text-muted-foreground hover:text-foreground data-[state=active]:border-primary data-[state=active]:bg-transparent data-[state=active]:text-foreground data-[state=active]:shadow-none dark:data-[state=active]:border-primary dark:data-[state=active]:bg-transparent';
	const open = (value: string) => goto(`?tab=${value}`, { keepFocus: true, noScroll: true });
	// The chosen tab may be out of sight.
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

{#if server}
	<Header {server} compact={tab !== 'overview'}>
		<Pick
			class="mb-3 w-full md:hidden"
			label={t('server.section')}
			bind:value={() => tab, open}
			options={tabs.map((item) => ({
				value: item.id,
				label: item.id === 'chat' && unread[id] ? `${item.label} (${unread[id]})` : item.label
			}))}
		/>
		<Tabs.Root value={tab} onValueChange={open} class="hidden overflow-x-auto md:block">
			<Tabs.List class="h-auto gap-1 bg-transparent p-0">
				{#each tabs as item (item.id)}
					<Tabs.Trigger value={item.id} class={LINE}>
						{item.label}
						{#if item.id === 'chat' && unread[id]}
							<span
								class="rounded-full bg-primary px-1.5 text-xs text-primary-foreground tabular-nums"
								aria-label={t('chat.unread', { count: unread[id] })}
							>
								{unread[id]}
							</span>
						{/if}
					</Tabs.Trigger>
				{/each}
			</Tabs.List>
		</Tabs.Root>
	</Header>
{/if}
<Page>
	{#if server}
		{#if operation}<OperationBar {operation} />{/if}
		{#if server.failure && !operation}
			<p
				class="flex items-center gap-3 rounded-lg border border-danger/40 bg-danger/10 p-4 text-sm"
				role="alert"
			>
				<TriangleAlert class="h-5 w-5 shrink-0 text-danger" />{failureText(server, clock.now)}
			</p>
		{/if}
		{#if server.needs_restart && !operation}
			<p
				class="flex items-center gap-3 rounded-lg border border-warn/40 bg-warn/10 p-4 text-sm"
				role="status"
			>
				<RotateCw class="h-5 w-5 shrink-0 text-warn" />{t('server.needs_restart_text')}
			</p>
		{/if}

		{#if server.events.length > 0}
			<p
				class="flex items-center gap-3 rounded-lg border border-primary/40 bg-primary/10 p-4 text-sm"
				role="status"
			>
				<PartyPopper class="h-5 w-5 shrink-0 text-primary" />{t('events.active_now', {
					names: new Intl.ListFormat(language.current).format(server.events)
				})}
			</p>
		{/if}

		{#key server.id}
			{#if tab === 'settings'}<Settings {server} />{:else if tab === 'chat'}<div class="space-y-6">
					<Chat {server} />
					<Greeting {server} />
					<Replies {server} />
					<Announcements {server} />
				</div>{:else if tab === 'console'}<Console {server} />{:else if tab === 'backups'}<Backups
					{server}
				/>{:else if tab === 'players'}<div class="space-y-6">
					<PlaySummary {server} />
					<People {server} />
				</div>{:else if tab === 'tribes'}<Tribes {server} />{:else if tab === 'census'}<Census
					{server}
				/>{:else if tab === 'mods'}<Mods {server} />{:else if tab === 'tasks'}<div
					class="space-y-6"
				>
					<Events {server} />
					<Tasks {server} />
					<Care {server} />
				</div>{:else}<Overview {server} />{/if}
		{/key}
	{:else if live.ready}
		<Empty icon={Trees} title={t('error.not_found')} text={t('server.missing')} />
	{/if}
</Page>
