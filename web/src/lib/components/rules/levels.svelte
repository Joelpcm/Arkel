<script lang="ts">
	import { WandSparkles } from '@lucide/svelte';
	import Pick from '$lib/components/pick.svelte';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import type { Editor } from '$lib/classes';
	import { language, t } from '$lib/i18n';
	import { curve, readRamp, writeRamp } from '$lib/rules';
	import Number from './number.svelte';

	let { rules, disabled, onrules, onchange }: Editor = $props();

	const RAMP = 'LevelExperienceRampOverrides';
	const POINTS = 'OverridePlayerLevelEngramPoints';
	const MOST = 2000;
	const PAGE = 100;
	/** The last ones, that the game keeps for ascending, notes and runes. */
	const KEPT = 100;
	const WHO = ['player', 'dino'] as const;
	const LIMIT = {
		player: 'OverrideMaxExperiencePointsPlayer',
		dino: 'OverrideMaxExperiencePointsDino'
	};

	// The first line is for the players and the second one for the creatures.
	let lines = $derived(rules[RAMP] ?? []);
	let ramps = $derived(lines.map(readRamp));
	let points = $derived(rules[POINTS] ?? []);

	const example = {
		player: { levels: '205', first: '5', last: '5000000', bend: '3' },
		dino: { levels: '188', first: '10', last: '4000000', bend: '3' }
	};
	let wanted = $state(example);
	let shown = $state({ player: PAGE, dino: PAGE });

	const whole = (value: string, least: number, most: number) =>
		Math.min(most, Math.max(least, Math.round(+value) || least));

	function setRamp(index: number, levels: number[]) {
		onrules(RAMP, [...lines.slice(0, index), writeRamp(levels), ...lines.slice(index + 1)]);
		// Without this the experience stops before the last level.
		onchange(LIMIT[WHO[index]], String(levels.at(-1) ?? ''));
	}
	function generate(index: number) {
		const { levels, first, last, bend } = wanted[WHO[index]];
		const count = whole(levels, 1, MOST);
		setRamp(index, curve(count, whole(first, 1, 1e9), whole(last, 1, 2e9), +bend));
		if (index === 0 && points.length > 0) fit(count);
	}
	function remove(index: number) {
		// The one of the creatures cannot be alone: it would be the players'.
		onrules(RAMP, index === 0 ? [] : lines.slice(0, 1));
		for (const who of WHO.slice(index)) onchange(LIMIT[who], '');
	}

	let same = $state('');
	/** One number for each level. */
	function fit(count: number) {
		const last = points.at(-1) ?? '10';
		onrules(
			POINTS,
			Array.from({ length: count }, (_, level) => points[level] ?? last)
		);
	}
	const count = (value: number) => value.toLocaleString(language.current);
</script>

{#snippet table(index: number)}
	{@const who = WHO[index]}
	{@const levels = ramps[index] ?? []}
	{@const withPoints = index === 0 && points.length > 0}
	{@const rows = Math.max(levels.length, withPoints ? points.length : 0)}
	<div class="max-h-96 overflow-y-auto rounded-lg border">
		<table class="w-full text-sm">
			<thead class="sticky top-0 z-10 bg-card text-left text-xs text-muted-foreground">
				<tr class="border-b">
					<th class="px-3 py-2 font-medium">{t('levels.level')}</th>
					{#if levels.length}
						<th class="px-3 py-2 font-medium">{t('levels.total')}</th>
						<th class="hidden px-3 py-2 font-medium sm:table-cell">{t('levels.step')}</th>
					{/if}
					{#if withPoints}<th class="px-3 py-2 font-medium">{t('levels.points')}</th>{/if}
				</tr>
			</thead>
			<tbody>
				{#each { length: Math.min(rows, shown[who]) }, level}
					<tr class="border-b last:border-0">
						<th class="px-3 py-1 text-left font-medium">{level + 1}</th>
						{#if levels.length}
							<td class="px-3 py-1">
								<Input
									type="number"
									class="h-8 min-w-24"
									min={0}
									step="1"
									value={levels[level] ?? ''}
									{disabled}
									aria-label={t('levels.total_of', { level: level + 1 })}
									onchange={(event) =>
										setRamp(
											index,
											levels.map((old, at) =>
												at === level ? whole(event.currentTarget.value, 0, 2e9) : old
											)
										)}
								/>
							</td>
							<td class="hidden px-3 py-1 text-muted-foreground tabular-nums sm:table-cell">
								+{count((levels[level] ?? 0) - (levels[level - 1] ?? 0))}
							</td>
						{/if}
						{#if withPoints}
							<td class="px-3 py-1">
								<Input
									type="number"
									class="h-8 min-w-20"
									min={0}
									step="1"
									value={points[level] ?? ''}
									{disabled}
									aria-label={t('levels.points_of', { level: level + 1 })}
									onchange={(event) =>
										onrules(
											POINTS,
											points.map((old, at) =>
												at === level ? String(whole(event.currentTarget.value, 0, 1e6)) : old
											)
										)}
								/>
							</td>
						{/if}
					</tr>
				{/each}
			</tbody>
		</table>
		{#if rows > shown[who]}
			<Button variant="ghost" size="sm" class="w-full" onclick={() => (shown[who] = rows)}>
				{t('rules.show_more', { count: rows - shown[who] })}
			</Button>
		{/if}
	</div>
{/snippet}

<div class="space-y-10">
	{#each WHO as who, index (who)}
		{@const levels = ramps[index] ?? []}
		<div class="space-y-4">
			<ToggleRow
				label={t(`levels.${who}`)}
				help={index === 1 && !ramps[0] ? t('levels.players_first') : t(`levels.${who}_help`)}
				disabled={disabled || (index === 1 && !ramps[0])}
				bind:checked={() => levels.length > 0, (on) => (on ? generate(index) : remove(index))}
			/>
			{#if index === 0 && levels.length > KEPT}
				<p class="text-sm">
					{t('levels.reach', { count: levels.length, level: levels.length - KEPT, kept: KEPT })}
				</p>
			{/if}
			{#if levels.length > 0}
				<div class="flex flex-wrap items-end gap-3 rounded-lg border bg-muted/20 p-4">
					<Number
						label={t('levels.count')}
						step="1"
						min={1}
						max={MOST}
						value={wanted[who].levels}
						{disabled}
						onchange={(value) => (wanted[who].levels = value)}
					/>
					<Number
						label={t('levels.first')}
						step="1"
						value={wanted[who].first}
						{disabled}
						onchange={(value) => (wanted[who].first = value)}
					/>
					<Number
						class="w-36"
						label={t('levels.last')}
						step="1"
						value={wanted[who].last}
						{disabled}
						onchange={(value) => (wanted[who].last = value)}
					/>
					<div class="w-56 space-y-1">
						<span class="block text-xs text-muted-foreground">{t('levels.bend')}</span>
						<Pick
							label={t('levels.bend')}
							bind:value={wanted[who].bend}
							{disabled}
							options={(['1', '2', '3', '5'] as const).map((value) => ({
								value,
								label: t(`levels.bend_${value}`)
							}))}
						/>
					</div>
					<Button variant="outline" {disabled} onclick={() => generate(index)}>
						<WandSparkles />{t('levels.generate')}
					</Button>
					<p class="basis-full text-xs text-muted-foreground">{t('levels.generate_help')}</p>
				</div>
			{/if}
			{#if index === 0}
				<ToggleRow
					label={t('levels.own_points')}
					help={t('levels.own_points_help')}
					{disabled}
					bind:checked={
						() => points.length > 0,
						(on) => (on ? fit(levels.length || +example.player.levels) : onrules(POINTS, []))
					}
				/>
				{#if points.length > 0}
					<div class="flex flex-wrap items-end gap-3">
						<Number
							class="w-36"
							label={t('levels.same')}
							step="1"
							placeholder="10"
							value={same}
							{disabled}
							onchange={(value) => (same = value)}
						/>
						<Button
							variant="outline"
							disabled={disabled || same === ''}
							onclick={() =>
								onrules(
									POINTS,
									points.map(() => String(whole(same, 0, 1e6)))
								)}
						>
							{t('levels.fill')}
						</Button>
						{#if levels.length > 0 && levels.length !== points.length}
							<Button variant="outline" {disabled} onclick={() => fit(levels.length)}>
								{t('levels.fit', { count: levels.length })}
							</Button>
						{/if}
					</div>
				{/if}
			{/if}
			{#if levels.length > 0 || (index === 0 && points.length > 0)}{@render table(index)}{/if}
		</div>
	{/each}
</div>
