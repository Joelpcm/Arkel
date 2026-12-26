<script lang="ts">
	import { Switch } from '$lib/components/ui/switch';

	let {
		label,
		help,
		checked = $bindable(false),
		disabled = false,
		onchange
	}: {
		label: string;
		help?: string;
		checked?: boolean;
		disabled?: boolean;
		onchange?: (checked: boolean) => void;
	} = $props();
</script>

<label class="flex items-center justify-between gap-4 rounded-lg border p-4">
	<span class="min-w-0">
		<span class="block text-sm font-medium">{label}</span>
		{#if help}<span class="mt-1 block text-xs text-muted-foreground">{help}</span>{/if}
	</span>
	<Switch bind:checked {disabled} onCheckedChange={onchange} aria-label={label} />
</label>
