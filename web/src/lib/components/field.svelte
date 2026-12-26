<script lang="ts">
	import type { Snippet } from 'svelte';
	import { Label } from '$lib/components/ui/label';

	let {
		id,
		label,
		help,
		children
	}: { id: string; label: string; help?: string; children: Snippet } = $props();
</script>

<div class="space-y-2">
	<Label for={id}>{label}</Label>
	{@render children()}
	{#if help}<p class="text-xs text-muted-foreground">{help}</p>{/if}
</div>
