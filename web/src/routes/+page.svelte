<script lang="ts">
	import { House } from '@lucide/svelte';
	import Page from '$lib/components/page.svelte';
	import PageHeader from '$lib/components/page-header.svelte';
	import { t } from '$lib/i18n';
</script>

<Page>
	<PageHeader icon={House} title={t('nav.dashboard')} subtitle={t('app.tagline')} />
</Page>
