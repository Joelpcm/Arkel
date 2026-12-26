<script lang="ts">
	import type { Snippet } from 'svelte';
	let { children }: { children: Snippet } = $props();
</script>

<div
	class="min-h-full flex-1 space-y-6 bg-linear-to-br from-background to-muted/10 p-4 sm:space-y-8 sm:p-8 sm:pt-6"
>
	{@render children()}
</div>
