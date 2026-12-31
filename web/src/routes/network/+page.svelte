<script lang="ts">
	import { Globe } from '@lucide/svelte';
	import Page from '$lib/components/page.svelte';
	import PageHeader from '$lib/components/page-header.svelte';
	import Section from '$lib/components/section.svelte';
	import WayMap from '$lib/components/way-map.svelte';
	import { t } from '$lib/i18n';
	import { live } from '$lib/live.svelte';
	import { network } from '$lib/network.svelte';

	let addresses = $derived([
		[t('network.public'), network.now?.public],
		[t('network.gateway'), network.now?.gateway],
		[t('network.lan'), network.now?.lan]
	]);
</script>

<Page>
	<PageHeader title={t('network.title')} subtitle={t('network.text')} />
	<Section icon={Globe} title={t('network.house')}>
		<dl class="grid gap-4 text-sm sm:grid-cols-3">
			{#each addresses as [label, value] (label)}
				<div>
					<dt class="text-muted-foreground">{label}</dt>
					<dd class="font-medium">{value ?? t('network.unknown_address')}</dd>
				</div>
			{/each}
		</dl>
	</Section>
	{#each live.servers as server (server.id)}
		<WayMap {server} title={server.name} />
	{/each}
</Page>
