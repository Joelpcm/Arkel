<script lang="ts">
	import type { Snippet } from 'svelte';
	let { children }: { children: Snippet } = $props();
</script>

<div class="mx-auto w-full max-w-[90rem] flex-1 space-y-6 p-4 sm:p-6 lg:px-8">
	{@render children()}
</div>
