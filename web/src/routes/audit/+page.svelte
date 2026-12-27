<script lang="ts">
	import { ScrollText } from '@lucide/svelte';
	import { onMount } from 'svelte';
	import { api } from '$lib/api/client';
	import type { AuditEntry } from '$lib/api/types';
	import Page from '$lib/components/page.svelte';
	import PageHeader from '$lib/components/page-header.svelte';
	import Pick from '$lib/components/pick.svelte';
	import { Button } from '$lib/components/ui/button';
	import * as Card from '$lib/components/ui/card';
	import { date } from '$lib/format';
	import { maybe, t } from '$lib/i18n';
	import { attempt, live } from '$lib/live.svelte';

	/** As many as the panel sends at a time. */
	const PAGE = 50;
	const GROUPS = [
		'server',
		'console',
		'config',
		'template',
		'mods',
		'player',
		'backup',
		'place',
		'panel',
		'task',
		'event',
		'cluster',
		'game',
		'operation',
		'user',
		'role',
		'settings',
		'auth'
	] as const;

	let entries = $state<AuditEntry[] | null>(null);
	let people = $state<string[]>([]);
	let more = $state(false);
	let filter = $state({ username: '', server: '', group: '' });
	let latest = 0;

	async function load(before?: number) {
		const asked = ++latest;
		const query = Object.entries({ ...filter, before: before ?? '' })
			.filter(([, value]) => value !== '')
			.map(([name, value]) => `${name}=${encodeURIComponent(value)}`);
		await attempt(async () => {
			const list = await api.get<AuditEntry[]>(`/audit?${query.join('&')}`);
			// Another filter was chosen while waiting.
			if (asked !== latest) return;
			entries = before ? [...(entries ?? []), ...list] : list;
			more = list.length === PAGE;
		});
	}
	onMount(() => {
		void load();
		void attempt(async () => (people = await api.get<string[]>('/audit/people')));
	});

	function serverName(entry: AuditEntry): string {
		if (!entry.server) return '';
		return (
			live.servers.find((server) => server.id === entry.server)?.name ?? t('audit.deleted_server')
		);
	}
	/** Who did it: people, or whoever tried to get in. */
	const who = (entry: AuditEntry) =>
		entry.action === 'auth.failed' ? t('audit.nobody') : entry.username;
	const what = (entry: AuditEntry) => maybe(`audit.${entry.action}`) ?? entry.action;
	const detail = (entry: AuditEntry) => {
		if (entry.action === 'operation.cancel')
			return maybe(`operation.${entry.detail}`) ?? entry.detail;
		if (entry.action === 'server.auto_restart')
			return maybe(`care.reason.${entry.detail}`) ?? entry.detail;
		if (entry.action === 'server.care')
			return entry.detail
				.split(', ')
				.map((name) => maybe(`care.short.${name}`) ?? name)
				.join(', ');
		if (['server.welcome', 'server.replies', 'server.announcements'].includes(entry.action))
			return maybe(`audit.${entry.detail}`) ?? entry.detail;
		return entry.detail;
	};
</script>

<Page>
	<PageHeader icon={ScrollText} title={t('audit.title')} subtitle={t('audit.subtitle')} />
	<div class="grid gap-3 sm:grid-cols-3">
		<Pick
			label={t('audit.person')}
			bind:value={filter.username}
			onchange={() => load()}
			options={[
				{ value: '', label: t('audit.anybody') },
				...people.map((name) => ({ value: name, label: name }))
			]}
		/>
		<Pick
			label={t('audit.server')}
			bind:value={filter.server}
			onchange={() => load()}
			options={[
				{ value: '', label: t('audit.any_server') },
				...live.servers.map((server) => ({ value: server.id, label: server.name }))
			]}
		/>
		<Pick
			label={t('audit.kind')}
			bind:value={filter.group}
			onchange={() => load()}
			options={[
				{ value: '', label: t('audit.anything') },
				...GROUPS.map((group) => ({ value: group, label: t(`audit.group.${group}`) }))
			]}
		/>
	</div>
	{#if entries}
		<Card.Root class="py-0 shadow-md">
			<ul class="divide-y">
				{#each entries as entry (entry.id)}
					<li class="flex flex-col gap-1 px-4 py-3 text-sm sm:flex-row sm:items-baseline sm:gap-4">
						<time
							class="shrink-0 text-xs text-muted-foreground tabular-nums sm:w-40"
							datetime={new Date(entry.at * 1000).toISOString()}
						>
							{date(entry.at)}
						</time>
						<p class="min-w-0 flex-1">
							<span class="font-medium">{who(entry)}</span>
							<span class="text-muted-foreground">·</span>
							{what(entry)}
							{#if entry.detail}
								<span class="break-words text-muted-foreground">{detail(entry)}</span>
							{/if}
						</p>
						{#if entry.server}
							<span class="shrink-0 text-xs text-muted-foreground">{serverName(entry)}</span>
						{/if}
					</li>
				{:else}
					<li class="p-10 text-center text-sm text-muted-foreground">{t('audit.empty')}</li>
				{/each}
			</ul>
		</Card.Root>
		{#if more}
			<div class="flex justify-center">
				<Button variant="outline" onclick={() => load(entries!.at(-1)!.id)}>
					{t('audit.more')}
				</Button>
			</div>
		{/if}
	{/if}
</Page>
