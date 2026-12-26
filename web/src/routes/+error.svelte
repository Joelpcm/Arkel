<script lang="ts">
	import { MapPinOff } from '@lucide/svelte';
	import { page } from '$app/state';
	import Empty from '$lib/components/empty.svelte';
	import Page from '$lib/components/page.svelte';
	import { Button } from '$lib/components/ui/button';
	import { t } from '$lib/i18n';

	let missing = $derived(page.status === 404);
</script>

<Page>
	<Empty
		icon={MapPinOff}
		title={t(missing ? 'page.missing' : 'page.failed')}
		text={t(missing ? 'page.missing_text' : 'page.failed_text')}
	>
		<Button href="/">{t('page.home')}</Button>
		{#if !missing}
			<Button variant="outline" onclick={() => location.reload()}>{t('common.retry')}</Button>
		{/if}
	</Empty>
</Page>
