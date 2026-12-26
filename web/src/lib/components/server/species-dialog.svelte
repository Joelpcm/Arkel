<script lang="ts">
	import { Mars, Venus } from '@lucide/svelte';
	import { api } from '$lib/api/client';
	import type { Creature, Server, Species } from '$lib/api/types';
	import { Badge } from '$lib/components/ui/badge';
	import { Button } from '$lib/components/ui/button';
	import * as Dialog from '$lib/components/ui/dialog';
	import { count } from '$lib/format';
	import { t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';

	let { server, species = $bindable() }: { server: Server; species: Species | null } = $props();

	const PAGE = 30;
	/** Side of the drawing, in its own units: 10 for each degree. */
	const SIDE = 1000;
	const LINES = [20, 40, 60, 80];

	let shown = $state<Species | null>(null);
	let found = $state<{ wild: Creature[]; tamed: Creature[] } | null>(null);
	let kind = $state<'wild' | 'tamed'>('wild');
	let limit = $state(PAGE);
	let near = $state<Creature | null>(null);
	let list = $derived(found?.[kind] ?? []);
	let placed = $derived({
		wild: found?.wild.filter((one) => one.at) ?? [],
		tamed: found?.tamed.filter((one) => one.at) ?? []
	});
	let drawn = $derived(placed.wild.length + placed.tamed.length > 0);

	$effect(() => {
		const one = species;
		if (!one) return;
		// It stays while the window closes.
		shown = one;
		found = near = null;
		limit = PAGE;
		kind = one.wild ? 'wild' : 'tamed';
		void attempt(async () => {
			const answer = await api.get<NonNullable<typeof found>>(
				`/servers/${server.id}/census/${encodeURIComponent(one.class)}`
			);
			if (species?.class === one.class) found = answer;
		});
	});

	const place = ([latitude, longitude]: [number, number]) =>
		`${latitude.toFixed(1)}, ${longitude.toFixed(1)}`;

	/** The one closest to the pointer. */
	function look(event: PointerEvent) {
		const box = (event.currentTarget as SVGElement).getBoundingClientRect();
		const x = ((event.clientX - box.left) / box.width) * 100;
		const y = ((event.clientY - box.top) / box.height) * 100;
		let [best, distance] = [null as Creature | null, 6 ** 2];
		for (const one of [...placed.tamed, ...placed.wild]) {
			const far = (one.at![1] - x) ** 2 + (one.at![0] - y) ** 2;
			if (far < distance) [best, distance] = [one, far];
		}
		near = best;
	}
</script>

{#snippet describe(one: Creature)}
	<span class="inline-flex items-center gap-1.5">
		{t('census.level', { level: one.level })}
		{#if one.female}
			<Venus class="h-3.5 w-3.5 text-muted-foreground" aria-label={t('census.female')} />
		{:else}
			<Mars class="h-3.5 w-3.5 text-muted-foreground" aria-label={t('census.male')} />
		{/if}
	</span>
	{#if one.baby}<Badge variant="secondary">{t('census.baby')}</Badge>{/if}
{/snippet}

<Dialog.Root
	bind:open={
		() => species !== null,
		(open) => {
			if (!open) species = null;
		}
	}
>
	<Dialog.Content class="max-h-[90dvh] overflow-y-auto {drawn ? 'sm:max-w-3xl' : ''}">
		{#if shown}
			<Dialog.Header>
				<Dialog.Title>{shown.name}</Dialog.Title>
				<Dialog.Description>
					{t('census.counts', { wild: count(shown.wild), tamed: count(shown.tamed) })}
				</Dialog.Description>
			</Dialog.Header>
			<div class="grid min-w-0 gap-5 {drawn ? 'sm:grid-cols-2' : ''}">
				{#if drawn}
					<figure class="min-w-0 space-y-2">
						<svg
							viewBox="0 0 {SIDE} {SIDE}"
							class="w-full touch-pan-y rounded-lg border bg-muted/40"
							role="img"
							aria-label={t('census.map', { name: shown.name })}
							onpointermove={look}
							onpointerdown={look}
							onpointerleave={() => (near = null)}
						>
							{#each LINES as line (line)}
								<path
									class="stroke-border"
									stroke-width="2"
									d="M{line * 10} 0V{SIDE}M0 {line * 10}H{SIDE}"
								/>
								<text class="fill-muted-foreground text-[30px]" x={line * 10 + 8} y="32">
									{line}
								</text>
								<text class="fill-muted-foreground text-[30px]" x="8" y={line * 10 - 8}>
									{line}
								</text>
							{/each}
							{#each placed.wild as one, index (index)}
								<circle
									class="fill-teal-600"
									fill-opacity={placed.wild.length > 300 ? 0.45 : 0.8}
									cx={one.at![1] * 10}
									cy={one.at![0] * 10}
									r={placed.wild.length > 300 ? 7 : 11}
								/>
							{/each}
							{#each placed.tamed as one, index (index)}
								<rect
									class="fill-amber-700 stroke-background dark:fill-amber-600"
									stroke-width="4"
									x={one.at![1] * 10 - 13}
									y={one.at![0] * 10 - 13}
									width="26"
									height="26"
									transform="rotate(45 {one.at![1] * 10} {one.at![0] * 10})"
								/>
							{/each}
							{#if near?.at}
								<circle
									class="fill-none stroke-foreground"
									stroke-width="5"
									cx={near.at[1] * 10}
									cy={near.at[0] * 10}
									r="22"
								/>
							{/if}
						</svg>
						<figcaption
							class="flex min-h-10 flex-wrap items-center gap-x-4 gap-y-1 text-xs text-muted-foreground"
						>
							{#if near?.at}
								<span class="flex flex-wrap items-center gap-2 text-foreground">
									{@render describe(near)}
									{#if near.name}<strong>{near.name}</strong>{/if}
									<span class="tabular-nums">{place(near.at)}</span>
								</span>
							{:else}
								{#if placed.wild.length > 0}
									<span class="flex items-center gap-1.5">
										<span class="h-2.5 w-2.5 rounded-full bg-teal-600"></span>{t('census.wild')}
									</span>
								{/if}
								{#if placed.tamed.length > 0}
									<span class="flex items-center gap-1.5">
										<span class="h-2.5 w-2.5 rotate-45 bg-amber-700 dark:bg-amber-600"></span>
										{t('census.tamed')}
									</span>
								{/if}
								<span>{t('census.map_help')}</span>
							{/if}
						</figcaption>
					</figure>
				{/if}
				<div class="min-w-0 space-y-3">
					{#if shown.wild > 0 && shown.tamed > 0}
						<div class="flex gap-1.5" role="group" aria-label={shown.name}>
							{#each ['wild', 'tamed'] as const as name (name)}
								<Button
									size="sm"
									variant={kind === name ? 'default' : 'outline'}
									aria-pressed={kind === name}
									onclick={() => {
										kind = name;
										limit = PAGE;
									}}
								>
									{t(`census.${name}`)}
									<span class="tabular-nums opacity-70">{count(shown[name])}</span>
								</Button>
							{/each}
						</div>
					{/if}
					<ul
						class="divide-y text-sm {drawn ? 'sm:max-h-80 sm:overflow-y-auto sm:pr-2' : ''}"
						aria-busy={!found}
					>
						{#each list.slice(0, limit) as one, index (index)}
							<li
								class="flex items-center gap-2 py-2"
								onpointerenter={() => (near = one.at ? one : null)}
								onpointerleave={() => (near = null)}
							>
								<div class="min-w-0 flex-1">
									{#if kind === 'tamed'}
										<p class="truncate font-medium">{one.name ?? t('census.unnamed')}</p>
										<p class="truncate text-xs text-muted-foreground">
											{[one.tribe, one.owner].filter(Boolean).join(' · ')}
										</p>
									{:else}
										<span class="flex items-center gap-2 tabular-nums">
											{@render describe(one)}
										</span>
									{/if}
								</div>
								<div class="shrink-0 text-right text-xs">
									{#if kind === 'tamed'}
										<p class="flex items-center justify-end gap-2 tabular-nums">
											{@render describe(one)}
										</p>
									{/if}
									{#if one.at}
										<p class="text-muted-foreground tabular-nums">{place(one.at)}</p>
									{/if}
								</div>
							</li>
						{/each}
						{#if list.length > limit}
							<li class="py-3 text-center">
								<Button variant="outline" size="sm" onclick={() => (limit += 200)}>
									{t('census.more', { count: count(list.length - limit) })}
								</Button>
							</li>
						{/if}
					</ul>
				</div>
			</div>
		{/if}
	</Dialog.Content>
</Dialog.Root>
