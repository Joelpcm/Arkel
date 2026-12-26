<script lang="ts">
	import { LoaderCircle } from '@lucide/svelte';
	import type { Operation } from '$lib/api/types';
	import { Progress } from '$lib/components/ui/progress';
	import { clock } from '$lib/clock.svelte';
	import { duration, percent } from '$lib/format';
	import { maybe } from '$lib/i18n';

	let { operation, compact = false }: { operation: Operation; compact?: boolean } = $props();
	let title = $derived(maybe(`operation.${operation.kind}`) ?? operation.kind);
	let step = $derived(maybe(`step.${operation.step}`) ?? operation.step);
</script>

{#if compact}
	<div class="space-y-1.5" role="status">
		<div class="flex items-center gap-2 text-xs text-muted-foreground">
			<LoaderCircle class="h-3.5 w-3.5 shrink-0 animate-spin" />
			<span class="truncate">{step}</span>
			{#if operation.progress !== null}
				<span class="ml-auto tabular-nums">{percent(operation.progress)}</span>
			{/if}
		</div>
		{#if operation.progress !== null}<Progress value={operation.progress} class="h-1.5" />{/if}
	</div>
{:else}
	<div class="rounded-xl border border-teal-500/30 bg-teal-500/5 p-4" role="status">
		<div class="flex items-center gap-3">
			<LoaderCircle class="h-5 w-5 shrink-0 animate-spin text-teal-600 dark:text-teal-400" />
			<div class="min-w-0 flex-1">
				<p class="font-medium">{title}</p>
				<p class="text-sm text-muted-foreground">{step}</p>
			</div>
			<div class="text-right text-sm tabular-nums">
				{#if operation.progress !== null}
					<p class="font-semibold">{percent(operation.progress)}</p>
				{/if}
				<p class="text-xs text-muted-foreground">
					{duration(clock.now - operation.started_at)}
				</p>
			</div>
		</div>
		{#if operation.progress !== null}<Progress value={operation.progress} class="mt-3" />{/if}
	</div>
{/if}
