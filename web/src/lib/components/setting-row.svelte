<script lang="ts">
	import { Undo2 } from '@lucide/svelte';
	import type { Setting } from '$lib/api/types';
	import { Button } from '$lib/components/ui/button';
	import { Textarea } from '$lib/components/ui/textarea';
	import { Input } from '$lib/components/ui/input';
	import { language, t } from '$lib/i18n';
	import { explain, problem, usual, written } from '$lib/limits';
	import { isChanged } from '$lib/presets';
	import Pick from './pick.svelte';
	import SearchPick, { type Choice } from './search-pick.svelte';

	let {
		setting,
		value,
		disabled = false,
		onchange
	}: {
		setting: Setting;
		/** Empty when the game's default is used. */
		value: string;
		disabled?: boolean;
		onchange: (value: string) => void;
	} = $props();

	let label = $derived(setting.label[language.current]);
	let help = $derived(setting.help?.[language.current]);
	let standard = $derived(
		setting.default === 'True'
			? t('settings.default_on')
			: setting.default === 'False'
				? t('settings.default_off')
				: t('settings.default')
	);
	let wrong = $derived(problem(value, setting.kind === 'number' ? setting : null));
	let numbers = $derived(usual(setting));
	let choices = $derived.by((): Choice[] => {
		if (!numbers) return [];
		const own = Number(value);
		const all = value && !wrong && !numbers.includes(own) ? [...numbers, own] : numbers;
		return all
			.toSorted((a, b) => a - b)
			.map((number) => ({
				value: String(number),
				label: written(number),
				mark: String(number) === setting.default ? t('settings.normal') : undefined,
				detail:
					setting.key === 'OverrideOfficialDifficulty' && number > 0
						? t('settings.level', { level: number * 30 })
						: undefined
			}));
	});
	/** What is written in the search, when it is a number the game takes. */
	function typed(query: string): string | null {
		const number = query.replace(',', '.');
		return number && problem(number, setting) === null ? String(Number(number)) : null;
	}
	// The game writes True, true or 1 depending on who edited the file.
	let bool = $derived(
		value === '' ? 'default' : ['true', '1'].includes(value.toLowerCase()) ? 'True' : 'False'
	);
</script>

<div
	class="flex flex-col gap-2 py-3 {setting.kind === 'lines'
		? ''
		: 'sm:flex-row sm:items-center sm:gap-6'}"
>
	<div class="min-w-0 flex-1">
		<label for="set-{setting.key}" class="text-sm font-medium">
			{label}{#if isChanged(value, setting.default)}<span
					class="ml-2 inline-block h-2 w-2 rounded-full bg-teal-500 align-middle"
					title={t('settings.changed')}
				></span><span class="sr-only">({t('settings.changed')})</span>{/if}
		</label>
		{#if help}<p class="text-xs text-muted-foreground">{help}</p>{/if}
		<p class="truncate font-mono text-[11px] text-muted-foreground/60">{setting.key}</p>
	</div>
	<div class="w-full {setting.kind === 'lines' ? '' : 'sm:w-56'}">
		<div class="flex w-full items-center gap-1 {setting.kind === 'lines' ? 'items-start' : ''}">
			{#if setting.kind === 'bool'}
				<Pick
					id="set-{setting.key}"
					value={bool}
					{disabled}
					options={[
						{ value: 'default', label: standard },
						{ value: 'True', label: t('common.on') },
						{ value: 'False', label: t('common.off') }
					]}
					onchange={(next) => onchange(next === 'default' ? '' : next)}
				/>
			{:else if setting.kind === 'lines'}
				<Textarea
					id="set-{setting.key}"
					maxlength={900}
					rows={3}
					value={value.replaceAll('\\n', '\n')}
					{disabled}
					oninput={(event) => onchange(event.currentTarget.value.replaceAll('\n', '\\n'))}
				/>
			{:else if numbers}
				<SearchPick
					id="set-{setting.key}"
					{value}
					{choices}
					{disabled}
					title={label}
					invalid={!!wrong}
					describedby={wrong ? `wrong-${setting.key}` : undefined}
					placeholder={setting.default ? written(Number(setting.default)) : t('settings.default')}
					own={typed}
					onpick={onchange}
				/>
			{:else}
				<Input
					id="set-{setting.key}"
					type={setting.kind}
					step="any"
					maxlength={1000}
					{value}
					{disabled}
					aria-invalid={!!wrong || undefined}
					aria-describedby={wrong ? `wrong-${setting.key}` : undefined}
					placeholder={setting.default ?? t('settings.default')}
					oninput={(event) => onchange(event.currentTarget.value)}
				/>
			{/if}
			<Button
				variant="ghost"
				size="icon"
				class="shrink-0 {value === '' ? 'invisible' : ''}"
				{disabled}
				onclick={() => onchange('')}
				title={t('settings.reset')}
				aria-label="{t('settings.reset')}: {label}"
			>
				<Undo2 />
			</Button>
		</div>
		{#if wrong}
			<p id="wrong-{setting.key}" class="mt-1 text-xs text-destructive">{explain(wrong)}</p>
		{/if}
	</div>
</div>
