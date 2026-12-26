<script lang="ts">
	import type { History, Usage } from '$lib/api/types';
	import { moments, pieces, ticks } from '$lib/chart';
	import { language, t } from '$lib/i18n';

	let {
		title,
		history,
		read,
		format,
		unit = 1,
		whole = false,
		worst = 'highest',
		hover = $bindable(null)
	}: {
		title: string;
		history: History;
		read: (point: Usage) => number | null;
		format: (value: number) => string;
		/** What the marks of the axis are round in. */
		unit?: number;
		whole?: boolean;
		/** Which end is the one to look at. */
		worst?: 'highest' | 'lowest';
		/** Point under the pointer, shared by the charts. */
		hover?: number | null;
	} = $props();

	const HEIGHT = 132;
	const TOP = 8;
	const BOTTOM = 20;
	const LEFT = 52;
	const RIGHT = 8;

	let width = $state(0);
	let values = $derived(history.points.map(read).filter((value) => value !== null));
	let highest = $derived(values.length ? Math.max(...values) : 0);
	let summary = $derived(
		values.length
			? t(`usage.${worst}`, {
					value: format(worst === 'highest' ? highest : Math.min(...values))
				})
			: ''
	);
	let marks = $derived(ticks(highest, unit, whole));
	let right = $derived(Math.max(LEFT + 1, width - RIGHT));

	const x = (at: number) =>
		LEFT + ((at - history.from) / (history.to - history.from)) * (right - LEFT);
	const y = (value: number) => HEIGHT - BOTTOM - (value / marks.at(-1)!) * (HEIGHT - BOTTOM - TOP);

	let lines = $derived(pieces(history.points, history.step, read));
	const path = (line: { at: number; value: number }[]) =>
		line
			.map(({ at, value }, i) => `${i ? 'L' : 'M'}${x(at).toFixed(1)} ${y(value).toFixed(1)}`)
			.join('');
	let times = $derived(moments(history.from, history.to, Math.max(2, Math.floor(width / 80))));
	let days = $derived(history.to - history.from > 2 * 86400);
	const moment = (at: number) =>
		new Date(at * 1000).toLocaleString(
			language.current,
			days ? { day: 'numeric', month: 'short' } : { hour: '2-digit', minute: '2-digit' }
		);
	const full = (at: number) =>
		new Date(at * 1000).toLocaleString(language.current, {
			weekday: 'short',
			day: 'numeric',
			hour: '2-digit',
			minute: '2-digit'
		});

	let point = $derived(hover === null ? undefined : history.points[hover]);
	let value = $derived(point ? read(point) : null);

	function track(event: PointerEvent & { currentTarget: Element }) {
		if (history.points.length === 0) return;
		const at = event.clientX - event.currentTarget.getBoundingClientRect().left;
		let best = 0;
		history.points.forEach((other, index) => {
			if (Math.abs(x(other.at) - at) < Math.abs(x(history.points[best].at) - at)) best = index;
		});
		hover = best;
	}

	function key(event: KeyboardEvent) {
		const last = history.points.length - 1;
		if (last < 0) return;
		const moves: Record<string, number> = {
			ArrowLeft: Math.max(0, (hover ?? last + 1) - 1),
			ArrowRight: Math.min(last, (hover ?? -1) + 1),
			Home: 0,
			End: last
		};
		if (!(event.key in moves)) return;
		event.preventDefault();
		hover = moves[event.key];
	}
</script>

<figure class="min-w-0">
	<figcaption class="mb-1 flex items-baseline justify-between gap-2 text-sm">
		<span class="font-medium">{title}</span>
		<span class="text-xs text-muted-foreground">
			{summary}
		</span>
	</figcaption>
	<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
	<div
		class="relative touch-pan-y rounded-md outline-none focus-visible:ring-2 focus-visible:ring-ring"
		style="height: {HEIGHT}px"
		bind:clientWidth={width}
		tabindex="0"
		role="img"
		aria-label="{title}. {summary}"
		onpointermove={track}
		onpointerdown={track}
		onpointerleave={() => (hover = null)}
		onkeydown={key}
		onblur={() => (hover = null)}
	>
		{#if width}
			<svg {width} height={HEIGHT} class="block text-teal-600 dark:text-[#14a89a]">
				{#each marks as mark (mark)}
					<line
						x1={LEFT}
						x2={right}
						y1={y(mark)}
						y2={y(mark)}
						class="stroke-border"
						shape-rendering="crispEdges"
					/>
					<text
						x={LEFT - 8}
						y={y(mark) + 3.5}
						text-anchor="end"
						class="fill-muted-foreground text-[10px] tabular-nums"
					>
						{format(mark)}
					</text>
				{/each}
				{#each times as at (at)}
					{#if x(at) > LEFT + 14 && x(at) < right - 14}
						<text
							x={x(at)}
							y={HEIGHT - 4}
							text-anchor="middle"
							class="fill-muted-foreground text-[10px]"
						>
							{moment(at)}
						</text>
					{/if}
				{/each}
				{#each lines as line (line[0].at)}
					{#if line.length === 1}
						<circle cx={x(line[0].at)} cy={y(line[0].value)} r="2" fill="currentColor" />
					{:else}
						<path
							d="{path(line)}L{x(line.at(-1)!.at)} {y(0)}L{x(line[0].at)} {y(0)}Z"
							fill="currentColor"
							fill-opacity="0.1"
						/>
						<path
							d={path(line)}
							fill="none"
							stroke="currentColor"
							stroke-width="2"
							stroke-linejoin="round"
							stroke-linecap="round"
						/>
					{/if}
				{/each}
				{#if point && value !== null}
					<line
						x1={x(point.at)}
						x2={x(point.at)}
						y1={TOP}
						y2={y(0)}
						class="stroke-muted-foreground/50"
					/>
					<circle
						cx={x(point.at)}
						cy={y(value)}
						r="4"
						fill="currentColor"
						stroke-width="2"
						class="stroke-card"
					/>
				{/if}
			</svg>
			{#if point && value !== null}
				<div
					class="pointer-events-none absolute top-0 z-10 rounded-md border bg-popover px-2 py-1 text-xs whitespace-nowrap shadow-md"
					style={x(point.at) > width / 2
						? `right: ${width - x(point.at) + 10}px`
						: `left: ${x(point.at) + 10}px`}
				>
					<span class="font-semibold">{format(value)}</span>
					<span class="text-muted-foreground">{full(point.at)}</span>
				</div>
			{/if}
		{/if}
	</div>
</figure>
