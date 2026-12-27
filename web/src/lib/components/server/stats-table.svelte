<script lang="ts">
	import { WandSparkles } from '@lucide/svelte';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import Number from '$lib/components/rules/number.svelte';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import { t, type Key } from '$lib/i18n';
	import { explain, limitsOf, problem } from '$lib/limits';
	import { isTrue } from '$lib/rules';
	import { RECOMMENDED_STATS, type Values } from '$lib/presets';

	let {
		values,
		disabled,
		onchange
	}: { values: Values; disabled: boolean; onchange: (key: string, value: string) => void } =
		$props();

	const GROUPS = ['Base', 'Player', 'DinoTamed', 'DinoTamed_Add', 'DinoTamed_Affinity', 'DinoWild'];
	const keyOf = (group: string, index: number) =>
		group === 'Base'
			? `PlayerBaseStatMultipliers[${index}]`
			: `PerLevelStatsMultiplier_${group}[${index}]`;
	/** What the game uses for tamed creatures when it is empty. */
	const NORMAL: Record<string, string> = {
		'DinoTamed[0]': '0.2',
		'DinoTamed[8]': '0.17',
		'DinoTamed_Add[0]': '0.14',
		'DinoTamed_Add[8]': '0.14',
		'DinoTamed_Affinity[0]': '0.44',
		'DinoTamed_Affinity[8]': '0.44'
	};
	/** Stats whose starting value the game does not let raise. */
	const FIXED = [6, 8, 9, 10, 11];
	/** Item stats, in the order of the game. */
	const CLAMPS = 8;

	let recommended = $derived(
		Object.entries(RECOMMENDED_STATS).every(([key, value]) => +(values[key] ?? '') === +value)
	);
	function recommend() {
		for (const [key, value] of Object.entries(RECOMMENDED_STATS)) onchange(key, value);
	}

	const wrongOf = (key: string) => problem(values[key] ?? '', limitsOf(key, []));
	/** The first thing to fix, said once under the table. */
	let first = $derived(
		Object.keys(values)
			.map(wrongOf)
			.find((wrong) => wrong !== null)
	);
</script>

<div class="mb-4 flex flex-wrap items-center gap-x-4 gap-y-2">
	<Button variant="outline" size="sm" disabled={disabled || recommended} onclick={recommend}>
		<WandSparkles />
		{t('stats.recommend')}
	</Button>
	<p class="min-w-60 flex-1 text-xs text-muted-foreground">{t('stats.recommend_text')}</p>
</div>
<div class="overflow-x-auto">
	<table class="w-full min-w-3xl text-sm">
		<thead>
			<tr class="border-b text-left text-xs text-muted-foreground">
				<th class="sticky left-0 bg-card py-2 pr-4 font-medium"></th>
				{#each GROUPS as group (group)}
					<th class="px-2 py-2 font-medium">{t(`stats.${group}` as Key)}</th>
				{/each}
			</tr>
		</thead>
		<tbody>
			{#each { length: 12 }, index}
				<tr class="border-b last:border-0">
					<th class="sticky left-0 bg-card py-2 pr-4 text-left font-medium">
						{t(`stat.${index}` as Key)}
					</th>
					{#each GROUPS as group (group)}
						{@const key = keyOf(group, index)}
						<td class="px-2 py-2">
							<Input
								type="number"
								step="any"
								min="0"
								class="h-8 w-full min-w-20"
								value={values[key] ?? ''}
								aria-invalid={!!wrongOf(key) || undefined}
								placeholder={NORMAL[`${group}[${index}]`] ?? '1'}
								disabled={disabled || (group === 'Base' && FIXED.includes(index))}
								aria-label="{t(`stat.${index}` as Key)}, {t(`stats.${group}` as Key)}"
								oninput={(event) => onchange(key, event.currentTarget.value)}
							/>
						</td>
					{/each}
				</tr>
			{/each}
		</tbody>
	</table>
</div>
{#if first}<p class="mt-3 text-xs text-destructive" role="status">{explain(first)}</p>{/if}
<p class="mt-3 text-xs text-muted-foreground">{t('stats.zero')}</p>

<div class="mt-8 space-y-3">
	<div>
		<h3 class="text-sm font-medium">{t('clamps.title')}</h3>
		<p class="mt-1 text-xs text-muted-foreground">{t('clamps.text')}</p>
	</div>
	<ToggleRow
		label={t('clamps.on')}
		help={t('clamps.on_help')}
		{disabled}
		bind:checked={
			() => isTrue(values.ClampItemStats ?? ''),
			(on) => onchange('ClampItemStats', on ? 'True' : '')
		}
	/>
	<div class="grid grid-cols-2 gap-3 sm:grid-cols-4">
		{#each { length: CLAMPS }, index}
			<Number
				class="w-full"
				label={t(`clamp.${index}` as Key)}
				step="1"
				max={65535}
				placeholder={t('clamps.none')}
				value={values[`ItemStatClamps[${index}]`] ?? ''}
				invalid={!!wrongOf(`ItemStatClamps[${index}]`)}
				{disabled}
				onchange={(value) => onchange(`ItemStatClamps[${index}]`, value)}
			/>
		{/each}
	</div>
</div>
