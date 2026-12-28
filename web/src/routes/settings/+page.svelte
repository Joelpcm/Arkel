<script lang="ts">
	import { Settings } from '@lucide/svelte';
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { api } from '$lib/api/client';
	import type { PanelSettings } from '$lib/api/types';
	import Page from '$lib/components/page.svelte';
	import PageHeader from '$lib/components/page-header.svelte';
	import CheckUp from '$lib/components/panel/check-up.svelte';
	import CurseForge from '$lib/components/panel/curseforge.svelte';
	import Discord from '$lib/components/panel/discord.svelte';
	import Disk from '$lib/components/panel/disk.svelte';
	import PanelBackup from '$lib/components/panel/panel-backup.svelte';
	import Places from '$lib/components/panel/places.svelte';
	import Secure from '$lib/components/panel/secure.svelte';
	import StatusPage from '$lib/components/panel/status-page.svelte';
	import Updates from '$lib/components/panel/updates.svelte';
	import Version from '$lib/components/panel/version.svelte';
	import SaveBar from '$lib/components/save-bar.svelte';
	import SideMenu from '$lib/components/side-menu.svelte';
	import { t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';

	const GROUPS = {
		game: ['updates', 'curseforge'],
		people: ['discord', 'status'],
		backups: ['places', 'panel'],
		arkel: ['check', 'secure', 'disk', 'version']
	} as const;
	type Group = keyof typeof GROUPS;
	type View = (typeof GROUPS)[Group][number];
	const VIEWS: readonly View[] = Object.values(GROUPS).flat();

	let view = $derived(
		VIEWS.find((other) => other === page.url.searchParams.get('view')) ?? 'updates'
	);
	const open = (value: string) => goto(`?view=${value}`, { keepFocus: true, noScroll: true });

	let saved = $state<PanelSettings | null>(null);
	let form = $state<PanelSettings | null>(null);
	let webhook = $state('');
	let key = $state('');
	let changed = (part: keyof PanelSettings) =>
		JSON.stringify(form?.[part]) !== JSON.stringify(saved?.[part]);
	/** Parts with something not saved. */
	let pending = $derived<Partial<Record<View, boolean>>>({
		updates: changed('updates'),
		curseforge: key !== '',
		discord: changed('discord') || webhook !== ''
	});
	let dirty = $derived(Object.values(pending).includes(true));
	let groups = $derived(
		(Object.keys(GROUPS) as Group[]).map((group) => ({
			name: t(`panel.group.${group}`),
			views: GROUPS[group].map((value: View) => ({
				value,
				label: t(`panel.${value}`),
				changed: pending[value]
			}))
		}))
	);

	function discard() {
		form = $state.snapshot(saved);
		webhook = key = '';
	}
	async function load() {
		await attempt(async () => {
			saved = await api.get<PanelSettings>('/settings');
			discard();
		});
	}
	onMount(() => void load());

	async function save() {
		const { updates, discord } = $state.snapshot(form!);
		const okay = await attempt(async () => {
			if (changed('updates')) await api.put('/settings/updates', updates);
			if (key) await api.put('/settings/curseforge', { key });
			if (changed('discord') || webhook) {
				const { events, language } = discord;
				// The weekly summary goes on Monday morning where whoever saves it is.
				const timezone = Intl.DateTimeFormat().resolvedOptions().timeZone;
				const body = { events, language, timezone, ...(webhook ? { webhook } : {}) };
				await api.put('/settings/discord', body);
			}
		}, t('common.saved'));
		if (okay) await load();
	}
</script>

<Page>
	<PageHeader icon={Settings} title={t('panel.title')} subtitle={t('panel.subtitle')} />
	<SideMenu label={t('panel.title')} {groups} {view} onchange={open}>
		{#if view === 'places'}
			<Places />
		{:else if view === 'panel'}
			<PanelBackup />
		{:else if view === 'status'}
			<StatusPage />
		{:else if view === 'check'}
			<CheckUp />
		{:else if view === 'secure'}
			<Secure />
		{:else if view === 'disk'}
			<Disk />
		{:else if view === 'version'}
			<Version />
		{:else if form && saved}
			{#if view === 'updates'}
				<Updates bind:updates={form.updates} saved={saved.updates} />
			{:else if view === 'curseforge'}
				<CurseForge
					bind:key
					configured={form.curseforge}
					onremoved={() => (form!.curseforge = saved!.curseforge = false)}
				/>
			{:else}
				<Discord
					bind:discord={form.discord}
					bind:webhook
					saved={saved.discord}
					onremoved={() => (form!.discord.configured = saved!.discord.configured = false)}
				/>
			{/if}
		{/if}
		<!-- What is changed in one part waits while the others are looked at. -->
		<SaveBar
			{dirty}
			onsave={save}
			ondiscard={discard}
			keeps={(to) => to.pathname === page.url.pathname}
		/>
	</SideMenu>
</Page>
