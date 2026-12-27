<!-- A small number with its label; empty means as in the game. -->
<script lang="ts">
	import { Input } from '$lib/components/ui/input';
	import { t } from '$lib/i18n';

	let {
		label,
		about,
		value,
		placeholder = t('rules.normal'),
		step = 'any',
		min = 0,
		max,
		disabled = false,
		invalid = false,
		class: width = 'w-28',
		onchange
	}: {
		label: string;
		/** What it belongs to, for screen readers. */
		about?: string;
		value: string;
		placeholder?: string;
		step?: string;
		min?: number;
		max?: number;
		disabled?: boolean;
		invalid?: boolean;
		class?: string;
		onchange: (value: string) => void;
	} = $props();
</script>

<label class="block space-y-1 {width}">
	<span class="block truncate text-xs text-muted-foreground" title={label}>{label}</span>
	<Input
		type="number"
		class="h-8"
		{step}
		{min}
		{max}
		{value}
		{placeholder}
		{disabled}
		aria-invalid={invalid || undefined}
		aria-label={about ? `${label}, ${about}` : label}
		oninput={(event) => onchange(event.currentTarget.value)}
	/>
</label>
