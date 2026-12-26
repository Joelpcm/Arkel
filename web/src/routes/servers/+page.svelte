<script lang="ts">
	import { Plus, Search, Server } from '@lucide/svelte';
	import { can } from '$lib/auth.svelte';
	import Empty from '$lib/components/empty.svelte';
	import Page from '$lib/components/page.svelte';
	import PageHeader from '$lib/components/page-header.svelte';
	import ServerCard from '$lib/components/server-card.svelte';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import { t } from '$lib/i18n';
	import { live, mapName } from '$lib/live.svelte';

	let query = $state('');
	let shown = $derived(
		live.servers.filter((server) =>
			`${server.name} ${mapName(server.map)}`.toLowerCase().includes(query.trim().toLowerCase())
		)
	);
</script>

<Page>
	<PageHeader icon={Server} title={t('servers.title')} subtitle={t('servers.subtitle')}>
		{#snippet actions()}
			{#if can('servers.create')}
				<Button href="/servers/new"><Plus />{t('nav.new_server')}</Button>
			{/if}
		{/snippet}
	</PageHeader>
	{#if live.servers.length > 0}
		<div class="relative max-w-md">
			<Search class="absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 text-muted-foreground" />
			<Input
				type="search"
				class="pl-9"
				placeholder={t('servers.search')}
				aria-label={t('servers.search')}
				bind:value={query}
			/>
		</div>
		<div class="grid gap-6 md:grid-cols-2 xl:grid-cols-3">
			{#each shown as server (server.id)}<ServerCard {server} />{/each}
		</div>
		{#if shown.length === 0}<Empty icon={Search} title={t('servers.no_results')} />{/if}
	{:else if live.ready}
		<Empty
			icon={Server}
			title={t('servers.none')}
			text={can('servers.create') ? t('servers.none_text') : t('servers.none_visible')}
		>
			{#if can('servers.create')}
				<Button href="/servers/new"><Plus />{t('servers.create')}</Button>
			{/if}
		</Empty>
	{/if}
</Page>
