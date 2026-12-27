<!-- How a server was played over the last days. -->
<script lang="ts">
	import { ChartColumn, Clock, UserPlus, Users } from '@lucide/svelte';
	import { api } from '$lib/api/client';
	import type { PlaySummary, Server } from '$lib/api/types';
	import Pick from '$lib/components/pick.svelte';
	import Section from '$lib/components/section.svelte';
	import StatCard from '$lib/components/stat-card.svelte';
	import { language, t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';
	import { hours } from '$lib/summary';

	let { server }: { server: Server } = $props();
	let id = $derived(server.id);

	let days = $state('7');
	let summary = $state<PlaySummary | null>(null);

	$effect(() => {
		const path = `/servers/${id}/summary?days=${days}`;
		void attempt(async () => (summary = await api.get<PlaySummary>(path)));
	});

	/** Against the same days before. */
	let change = $derived.by(() => {
		if (!summary) return undefined;
		const { seconds, seconds_before: before, days: count } = summary;
		if (before === 0) return seconds > 0 ? t('summary.none_before', { count }) : undefined;
		const percent = Math.round(((seconds - before) / before) * 100);
		return t('summary.against', {
			change: `${percent > 0 ? '+' : ''}${percent} %`,
			count
		});
	});
	let most = $derived(Math.max(1, ...(summary?.top.map((active) => active.seconds) ?? [])));
	const when = (at: number) =>
		new Date(at * 1000).toLocaleString(language.current, {
			weekday: 'short',
			day: 'numeric',
			hour: '2-digit',
			minute: '2-digit'
		});
</script>

<Section icon={ChartColumn} title={t('summary.title')} text={t('summary.text')}>
	{#snippet actions()}
		<Pick
			class="w-40"
			label={t('summary.range')}
			bind:value={days}
			options={['7', '30'].map((value) => ({
				value,
				label: t('summary.days', { count: value })
			}))}
		/>
	{/snippet}
	{#if summary}
		<div class="space-y-6">
			<div class="grid gap-4 sm:grid-cols-3">
				<StatCard
					icon={Users}
					label={t('summary.players')}
					value={String(summary.players)}
					detail={summary.new === 1
						? t('summary.new_one')
						: t('summary.new', { count: summary.new })}
				/>
				<StatCard
					icon={Clock}
					label={t('summary.played')}
					value={hours(summary.seconds)}
					detail={change}
				/>
				<StatCard
					icon={UserPlus}
					label={t('summary.peak')}
					value={String(summary.peak)}
					detail={summary.peak_at ? when(summary.peak_at) : t('summary.nobody_online')}
				/>
			</div>
			<div class="space-y-3">
				<p class="text-sm font-medium">{t('summary.top')}</p>
				{#each summary.top as active, index (active.id)}
					<div class="space-y-1.5 text-sm" title="{active.name}: {hours(active.seconds)}">
						<div class="flex items-baseline gap-3">
							<span class="w-4 shrink-0 text-right text-muted-foreground tabular-nums">
								{index + 1}
							</span>
							<span class="min-w-0 flex-1 truncate font-medium">{active.name}</span>
							<span class="shrink-0 text-muted-foreground tabular-nums">
								{hours(active.seconds)}
							</span>
						</div>
						<div class="ml-7 h-1.5 rounded-full bg-muted" aria-hidden="true">
							<div
								class="h-full rounded-full bg-teal-600"
								style="width: {Math.max(2, (active.seconds / most) * 100)}%"
							></div>
						</div>
					</div>
				{:else}
					<p class="rounded-lg border border-dashed p-4 text-center text-sm text-muted-foreground">
						{t('summary.empty', { count: summary.days })}
					</p>
				{/each}
			</div>
		</div>
	{/if}
</Section>
