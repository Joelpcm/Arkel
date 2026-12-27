<!-- One small chart per core of the machine, at most 16: more are put together. -->
<script lang="ts">
	import { Cpu } from '@lucide/svelte';
	import Section from '$lib/components/section.svelte';
	import { average, groups, KEEP } from '$lib/cores';
	import { percent } from '$lib/format';
	import { t } from '$lib/i18n';
	import { live } from '$lib/live.svelte';
	import { cores as coresText } from '$lib/components/server/choices';

	let shown = $derived(groups(live.cores));
	let count = $derived(live.cores.at(-1)?.cores.length ?? 0);
	let total = $derived(average(live.cores.at(-1)?.cores ?? []));

	const name = (from: number, to: number) =>
		from === to
			? t('cores.one', { number: from + 1 })
			: t('cores.some', { from: from + 1, to: to + 1 });

	/** The newest sample on the right; the same scale, 0 to 100, for all. */
	function line(series: number[]): string {
		const start = KEEP - series.length;
		return series.map((value, index) => `${start + index},${100 - value}`).join(' ');
	}
	function area(series: number[]): string {
		const start = KEEP - series.length;
		return `M${start},100 L${line(series).replaceAll(' ', ' L')} L${KEEP - 1},100 Z`;
	}
</script>

{#if shown.length}
	<Section
		icon={Cpu}
		title={t('cores.title')}
		text={t('cores.text', { total: percent(total), count: coresText(count * 100) })}
	>
		<ul
			class="grid gap-2 {shown.length <= 4
				? 'grid-cols-2 sm:grid-cols-4 xl:grid-cols-2'
				: 'grid-cols-4 sm:grid-cols-8 xl:grid-cols-4'}"
		>
			{#each shown as group (group.from)}
				{@const label = `${name(group.from, group.to)}: ${percent(group.now)}`}
				<li class="rounded-lg border px-2 pt-1.5 pb-1" title={label} aria-label={label}>
					<p class="truncate text-[11px] text-muted-foreground">
						<!-- Groups only fit as numbers; the whole name is in the title. -->
						{group.from === group.to
							? name(group.from, group.to)
							: `${group.from + 1}–${group.to + 1}`}
					</p>
					<p class="text-sm font-semibold tabular-nums">{percent(group.now)}</p>
					<svg
						class="mt-1 h-7 w-full overflow-visible"
						viewBox="0 0 {KEEP - 1} 100"
						preserveAspectRatio="none"
						aria-hidden="true"
					>
						<line
							x1="0"
							x2={KEEP - 1}
							y1="100"
							y2="100"
							class="stroke-border"
							vector-effect="non-scaling-stroke"
						/>
						{#if group.series.length > 1}
							<path d={area(group.series)} class="fill-teal-500/15" />
							<polyline
								points={line(group.series)}
								fill="none"
								class="stroke-teal-500"
								stroke-width="1.5"
								stroke-linejoin="round"
								vector-effect="non-scaling-stroke"
							/>
						{/if}
					</svg>
				</li>
			{/each}
		</ul>
	</Section>
{/if}
