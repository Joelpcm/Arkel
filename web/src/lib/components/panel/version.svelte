<!-- The version of Arkel, and the new one when there is one. -->
<script lang="ts">
	import { CircleArrowUp, History, PackageCheck, Terminal } from '@lucide/svelte';
	import { onMount } from 'svelte';
	import { api } from '$lib/api/client';
	import type { News, PanelVersion } from '$lib/api/types';
	import { clock } from '$lib/clock.svelte';
	import CopyButton from '$lib/components/copy-button.svelte';
	import Section from '$lib/components/section.svelte';
	import { ago } from '$lib/format';
	import { language, t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';

	let news = $state.raw<News | null>(null);
	let latest = $derived(news?.newer[0]);
	let command = $derived(`cd ${news?.source ?? 'Arkel'} && git pull && ./install.sh`);
	onMount(() => void attempt(async () => (news = await api.get<News>('/news'))));
</script>

{#snippet changes(versions: PanelVersion[])}
	<div class="space-y-5">
		{#each versions as version (version.version)}
			<div>
				<h3 class="text-sm font-semibold tabular-nums">{version.version}</h3>
				<ul class="mt-2 list-disc space-y-1.5 pl-5 text-sm marker:text-teal-500">
					{#each language.current === 'es' ? version.es : version.en as change, index (index)}
						<li>{change}</li>
					{/each}
				</ul>
			</div>
		{/each}
	</div>
{/snippet}

{#if news}
	{#if latest}
		<Section
			icon={CircleArrowUp}
			title={t('version.new', { version: latest.version })}
			text={t('version.now', { version: news.version })}
		>
			{@render changes(news.newer)}
		</Section>
		<Section icon={Terminal} title={t('version.how')} text={t('version.how_text')}>
			<div class="flex items-start gap-1 rounded-lg bg-muted p-3">
				<code class="flex-1 py-1 text-sm break-all">{command}</code>
				<CopyButton text={command} />
			</div>
		</Section>
		<Section icon={History} title={t('version.history')}>{@render changes(news.older)}</Section>
	{:else}
		<Section
			icon={PackageCheck}
			title={t('version.now', { version: news.version })}
			text={news.watched && news.checked_at
				? t('version.latest', { ago: ago(news.checked_at, clock.now) })
				: t('version.unwatched')}
		>
			{@render changes(news.older)}
		</Section>
	{/if}
{/if}
