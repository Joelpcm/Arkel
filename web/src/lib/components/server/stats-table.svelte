<script lang="ts">
	import { Input } from '$lib/components/ui/input';
	import { t, type Key } from '$lib/i18n';
	import { type Values } from '$lib/presets';

	let {
		values,
		disabled,
		onchange
	}: { values: Values; disabled: boolean; onchange: (key: string, value: string) => void } =
		$props();

	const GROUPS = ['Player', 'DinoTamed', 'DinoTamed_Add', 'DinoTamed_Affinity', 'DinoWild'];
	const keyOf = (group: string, index: number) => `PerLevelStatsMultiplier_${group}[${index}]`;
</script>

<div class="overflow-x-auto">
	<table class="w-full min-w-2xl text-sm">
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
								placeholder="1"
								{disabled}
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
