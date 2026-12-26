<script lang="ts" module>
	export interface Option {
		value: string;
		label: string;
	}
</script>

<script lang="ts">
	import * as Select from '$lib/components/ui/select';

	let {
		value = $bindable(''),
		options,
		id,
		label,
		placeholder = '',
		disabled = false,
		class: className = 'w-full',
		onchange
	}: {
		value?: string;
		options: Option[];
		id?: string;
		/** For screen readers, when there is no visible label. */
		label?: string;
		/** While nothing is chosen. */
		placeholder?: string;
		disabled?: boolean;
		class?: string;
		onchange?: (value: string) => void;
	} = $props();
</script>

<Select.Root
	type="single"
	{disabled}
	bind:value={
		() => value,
		(next) => {
			value = next;
			onchange?.(next);
		}
	}
>
	<Select.Trigger {id} class={className} aria-label={label}>
		<span class="truncate">
			{options.find((option) => option.value === value)?.label ?? (value || placeholder)}
		</span>
	</Select.Trigger>
	<Select.Content class="max-h-80">
		{#each options as option (option.value)}
			<Select.Item value={option.value} label={option.label} />
		{/each}
	</Select.Content>
</Select.Root>
