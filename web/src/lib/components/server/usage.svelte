<script lang="ts">
	import { ChartLine, Table } from '@lucide/svelte';
	import { api } from '$lib/api/client';
	import type { History, Server, Usage } from '$lib/api/types';
	import Section from '$lib/components/section.svelte';
	import { Button } from '$lib/components/ui/button';
	import { bytes, date, percent } from '$lib/format';
	import { t } from '$lib/i18n';
	import { share } from '$lib/cores';
	import { attempt, live } from '$lib/live.svelte';
	import UsageChart from './usage-chart.svelte';

	let { server }: { server: Server } = $props();

	const RANGES = [24, 168, 720] as const;
	const GIB = 1024 ** 3;

	let hours = $state<(typeof RANGES)[number]>(24);
	let history = $state.raw<History | null>(null);
	let loading = $state(false);
	let hover = $state<number | null>(null);
	let table = $state(false);
	let id = $derived(server.id);

	$effect(() => {
		const path = `/servers/${id}/history?hours=${hours}`;
		let current = true;
		const load = () =>
			attempt(async () => {
				const next = await api.get<History>(path);
				if (!current) return;
				hover = null;
				history = next;
				loading = false;
			});
		loading = true;
		void load();
		const timer = setInterval(load, 60_000);
		return () => {
			current = false;
			clearInterval(timer);
		};
	});

	const players = (value: number) => String(value);
	const times = (value: number) => t('fps.value', { value });
	/** Of what the map may use, as in its card. */
	const cpu = (p: Usage) => share(p.cpu, server.cpu_limit, live.game?.cpus ?? 1);
	const charts = [
		{ key: 'server.memory', read: (p: Usage) => p.memory, format: bytes, unit: GIB },
		{ key: 'server.cpu', read: cpu, format: percent },
		{ key: 'server.players', read: (p: Usage) => p.players, format: players, whole: true },
		{
			key: 'server.fps',
			read: (p: Usage) => p.fps,
			format: times,
			whole: true,
			worst: 'lowest'
		}
	] as const;
	const cell = (value: number | null, format: (value: number) => string) =>
		value === null ? '—' : format(value);
</script>

{#snippet actions()}
	{#if history?.points.length}
		<Button
			variant="ghost"
			size="icon"
			aria-pressed={table}
			aria-label={t(table ? 'usage.charts' : 'usage.table')}
			title={t(table ? 'usage.charts' : 'usage.table')}
			onclick={() => (table = !table)}
		>
			{#if table}<ChartLine />{:else}<Table />{/if}
		</Button>
	{/if}
{/snippet}

<Section icon={ChartLine} title={t('usage.title')} text={t('usage.text')} {actions}>
	<div class="mb-4 flex flex-wrap gap-1" role="group" aria-label={t('usage.range')}>
		{#each RANGES as value (value)}
			<Button
				size="sm"
				variant={hours === value ? 'secondary' : 'ghost'}
				aria-pressed={hours === value}
				onclick={() => (hours = value)}
			>
				{t(`usage.range_${value}`)}
			</Button>
		{/each}
	</div>
	{#if history}
		<div class="transition-opacity {loading ? 'opacity-50' : ''}">
			{#if history.points.length === 0}
				<p class="py-8 text-center text-sm text-muted-foreground">{t('usage.none')}</p>
			{:else if table}
				<div class="max-h-96 overflow-auto rounded-lg border">
					<table class="w-full text-sm tabular-nums">
						<thead class="sticky top-0 bg-card text-left text-muted-foreground">
							<tr>
								<th class="p-2 font-medium">{t('usage.when')}</th>
								{#each charts as { key } (key)}
									<th class="p-2 text-right font-medium">{t(key)}</th>
								{/each}
							</tr>
						</thead>
						<tbody class="divide-y">
							{#each history.points.toReversed() as point (point.at)}
								<tr>
									<td class="p-2 whitespace-nowrap">{date(point.at)}</td>
									{#each charts as { key, read, format } (key)}
										<td class="p-2 text-right whitespace-nowrap">{cell(read(point), format)}</td>
									{/each}
								</tr>
							{/each}
						</tbody>
					</table>
				</div>
			{:else}
				<div class="grid gap-6 lg:grid-cols-2">
					{#each charts as { key, ...chart } (key)}
						<UsageChart title={t(key)} {history} {...chart} bind:hover />
					{/each}
				</div>
			{/if}
		</div>
	{/if}
</Section>
