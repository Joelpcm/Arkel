<!-- The version of Arkel, and the new one when there is one. -->
<script lang="ts">
	import {
		CircleArrowUp,
		Download,
		History,
		PackageCheck,
		RefreshCw,
		Terminal,
		TriangleAlert
	} from '@lucide/svelte';
	import { onMount } from 'svelte';
	import { api } from '$lib/api/client';
	import type { News, PanelUpdate, PanelVersion } from '$lib/api/types';
	import { clock } from '$lib/clock.svelte';
	import CopyButton from '$lib/components/copy-button.svelte';
	import Section from '$lib/components/section.svelte';
	import { Button } from '$lib/components/ui/button';
	import { confirm } from '$lib/confirm.svelte';
	import { ago } from '$lib/format';
	import { language, maybe, t } from '$lib/i18n';
	import { attempt, live } from '$lib/live.svelte';
	import UpdateSteps from './update-steps.svelte';

	const DAY = 86_400;

	let news = $state.raw<News | null>(null);
	/** The panel does not answer: it is changing its version. */
	let closed = $state(false);
	let log = $state<string | null>(null);
	let latest = $derived(news?.newer[0]);
	let command = $derived(`cd ${news?.source ?? 'Arkel'} && git pull && ./install.sh`);
	let doing = $derived(news?.update?.status === 'running' ? news.update : null);
	let failure = $derived(news?.update?.status === 'failed' ? news.update : null);
	let updated = $derived(
		news?.update?.status === 'done' &&
			news.update.want === 'install' &&
			clock.now - news.update.at < DAY
	);

	async function load() {
		const fresh = await api.get<News>('/news');
		// This page belongs to the version before.
		if (news && fresh.version !== news.version) location.reload();
		news = fresh;
		closed = false;
	}
	onMount(() => void attempt(load));

	// The live data hears of a new version within a minute: this page too, and
	// not only when it opens.
	let heard: string | null | undefined;
	$effect(() => {
		const now = live.game?.panel ?? null;
		if (heard !== undefined && now !== heard) void attempt(load);
		heard = now;
	});

	$effect(() => {
		if (!doing) return;
		const timer = setInterval(() => void load().catch(() => (closed = true)), 2000);
		return () => clearInterval(timer);
	});

	async function ask(want: PanelUpdate['want']) {
		log = null;
		await attempt(async () => {
			await api.post('/news/update', { want });
			await load();
		});
	}

	async function install() {
		const yes = await confirm({
			title: t('version.install_title', { version: latest?.version ?? '' }),
			text: t('version.install_text'),
			action: t('version.install')
		});
		if (yes) await ask('install');
	}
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

{#snippet check()}
	<Button variant="outline" size="sm" disabled={!!doing} onclick={() => ask('check')}>
		<RefreshCw class={doing?.want === 'check' ? 'animate-spin' : ''} />{t('version.check')}
	</Button>
{/snippet}

{#snippet failed(update: PanelUpdate)}
	<div class="space-y-3 rounded-lg border border-red-500/40 bg-red-500/10 p-4 text-sm" role="alert">
		<p class="flex items-start gap-2">
			<TriangleAlert class="mt-0.5 h-4 w-4 shrink-0 text-red-500" />
			{maybe(`version.failed.${update.error}`) ?? update.error}
		</p>
		{#if update.want === 'install'}
			<details
				ontoggle={(event) => {
					if (event.currentTarget.open)
						void attempt(async () => (log = await api.get<string>('/news/log')));
				}}
			>
				<summary class="cursor-pointer text-muted-foreground">{t('version.details')}</summary>
				<!-- What matters is at the end. -->
				<pre
					{@attach (box) => {
						if (log) box.scrollTop = box.scrollHeight;
					}}
					class="mt-2 max-h-72 overflow-auto rounded-lg bg-background p-3 text-xs whitespace-pre-wrap">{log ??
						''}</pre>
			</details>
		{/if}
	</div>
{/snippet}

{#if news}
	{#if latest}
		<Section
			icon={CircleArrowUp}
			title={t('version.new', { version: latest.version })}
			text={t('version.now', { version: news.version })}
		>
			<div class="space-y-6">
				{#if doing?.want === 'install'}
					<UpdateSteps update={doing} {closed} />
				{:else}
					{#if failure}{@render failed(failure)}{/if}
					{#if news.updates}
						<div class="flex flex-wrap items-center gap-x-4 gap-y-2">
							<Button onclick={install} disabled={!!doing}>
								<Download />{failure?.want === 'install'
									? t('version.again')
									: t('version.install')}
							</Button>
							<p class="text-sm text-muted-foreground">{t('version.install_note')}</p>
						</div>
					{/if}
				{/if}
				{@render changes(news.newer)}
			</div>
		</Section>
		{#if !news.updates || failure?.want === 'install'}
			<Section icon={Terminal} title={t('version.how')} text={t('version.how_text')}>
				<div class="flex items-start gap-1 rounded-lg bg-muted p-3">
					<code class="flex-1 py-1 text-sm break-all">{command}</code>
					<CopyButton text={command} />
				</div>
			</Section>
		{/if}
		<Section icon={History} title={t('version.history')}>{@render changes(news.older)}</Section>
	{:else}
		<Section
			icon={PackageCheck}
			title={t('version.now', { version: news.version })}
			text={news.watched && news.checked_at
				? t('version.latest', { ago: ago(news.checked_at, clock.now) })
				: t('version.unwatched')}
			actions={news.updates ? check : undefined}
		>
			<div class="space-y-6">
				{#if failure}{@render failed(failure)}{/if}
				{#if updated && news.update}
					<p class="rounded-lg border border-teal-500/30 bg-teal-500/5 p-4 text-sm">
						{t('version.updated', { ago: ago(news.update.at, clock.now) })}
					</p>
				{/if}
				{@render changes(news.older)}
			</div>
		</Section>
	{/if}
{/if}
