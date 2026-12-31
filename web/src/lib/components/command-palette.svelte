<!-- Go anywhere by writing a part of its name. -->
<script lang="ts">
	import {
		CircleUser,
		House,
		Network,
		Plus,
		Route,
		ScrollText,
		Settings,
		Users
	} from '@lucide/svelte';
	import type { Component } from 'svelte';
	import { goto } from '$app/navigation';
	import { can } from '$lib/auth.svelte';
	import * as Command from '$lib/components/ui/command';
	import { t } from '$lib/i18n';
	import { live, mapName } from '$lib/live.svelte';
	import { PHASE_COLOR, phaseName } from './status';

	let { open = $bindable(false) }: { open?: boolean } = $props();

	const VIEWS = [
		'updates',
		'curseforge',
		'discord',
		'status',
		'places',
		'panel',
		'check',
		'secure',
		'disk',
		'version'
	] as const;
	const TABS = ['console', 'chat', 'players', 'settings', 'backups'] as const;

	let pages = $derived(
		(
			[
				[House, t('nav.dashboard'), '/', true],
				[Plus, t('nav.new_server'), '/servers/new', can('servers.create')],
				[Network, t('nav.clusters'), '/clusters', live.clusters.length > 0 || can('clusters.edit')],
				[Route, t('nav.network'), '/network', live.servers.length > 0],
				[Users, t('nav.users'), '/users', can('users.manage')],
				[ScrollText, t('nav.audit'), '/audit', can('audit.view')],
				[CircleUser, t('account.title'), '/account', true]
			] as [Component, string, string, boolean][]
		).filter(([, , , allowed]) => allowed)
	);

	function onkeydown(event: KeyboardEvent) {
		if (event.key.toLowerCase() !== 'k' || !(event.metaKey || event.ctrlKey) || event.repeat)
			return;
		event.preventDefault();
		open = !open;
	}
	function go(to: string) {
		open = false;
		void goto(to);
	}
</script>

<svelte:window {onkeydown} />

<Command.Dialog bind:open title={t('search.open')} description={t('search.text')}>
	<Command.Input placeholder={t('search.text')} />
	<Command.List>
		<Command.Empty>{t('search.nothing')}</Command.Empty>
		{#if live.servers.length}
			<Command.Group heading={t('nav.servers')}>
				{#each live.servers as server (server.id)}
					<Command.Item
						value="{server.name} {server.id}"
						keywords={[mapName(server.map)]}
						onSelect={() => go(`/servers/${server.id}`)}
					>
						<span class="mx-1 h-2 w-2 shrink-0 rounded-full {PHASE_COLOR[server.phase].dot}"></span>
						<span class="truncate">{server.name}</span>
						<span class="ml-auto text-xs text-muted-foreground">{phaseName(server.phase)}</span>
					</Command.Item>
				{/each}
			</Command.Group>
			<Command.Group heading={t('search.inside')}>
				{#each live.servers as server (server.id)}
					{#each TABS.filter((tab) => (tab !== 'console' && tab !== 'chat') || can('console.view', server.id)) as tab (tab)}
						{#if tab !== 'backups' || can('backups.view', server.id)}
							<Command.Item
								value="{server.name} {t(`server.${tab}`)} {server.id}"
								onSelect={() => go(`/servers/${server.id}?tab=${tab}`)}
							>
								<span class="truncate">{server.name}</span>
								<span class="text-muted-foreground">{t(`server.${tab}`)}</span>
							</Command.Item>
						{/if}
					{/each}
				{/each}
			</Command.Group>
		{/if}
		<Command.Group heading={t('search.pages')}>
			{#each pages as [Icon, label, to] (to)}
				<Command.Item value={label} onSelect={() => go(to)}><Icon />{label}</Command.Item>
			{/each}
		</Command.Group>
		{#if can('settings.manage')}
			<Command.Group heading={t('nav.settings')}>
				{#each VIEWS as view (view)}
					<Command.Item
						value="{t('nav.settings')} {t(`panel.${view}`)}"
						onSelect={() => go(`/settings?view=${view}`)}
					>
						<Settings />{t(`panel.${view}`)}
					</Command.Item>
				{/each}
			</Command.Group>
		{/if}
	</Command.List>
</Command.Dialog>
