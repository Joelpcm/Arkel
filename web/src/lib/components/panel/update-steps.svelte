<!-- How the installation of a new version goes. -->
<script lang="ts">
	import { Check, Circle, LoaderCircle } from '@lucide/svelte';
	import type { PanelUpdate } from '$lib/api/types';
	import { clock } from '$lib/clock.svelte';
	import { ago } from '$lib/format';
	import { t, type Key } from '$lib/i18n';

	/** `closed`: the panel does not answer, as happens in the last step. */
	let { update, closed }: { update: PanelUpdate; closed: boolean } = $props();
	const STEPS = ['download', 'build', 'start'];
	let current = $derived(closed ? 2 : Math.max(0, STEPS.indexOf(update.step ?? '')));
</script>

<div class="space-y-4" role="status">
	<ol class="space-y-3">
		{#each STEPS as step, index (step)}
			<li class="flex items-start gap-3 text-sm {index > current ? 'text-muted-foreground' : ''}">
				{#if index < current}
					<Check class="mt-0.5 h-4 w-4 shrink-0 text-teal-600 dark:text-teal-400" />
				{:else if index === current}
					<LoaderCircle
						class="mt-0.5 h-4 w-4 shrink-0 animate-spin text-teal-600 dark:text-teal-400"
					/>
				{:else}
					<Circle class="mt-0.5 h-4 w-4 shrink-0" />
				{/if}
				<div>
					<p class={index === current ? 'font-medium' : ''}>{t(`version.step.${step}` as Key)}</p>
					{#if index === current}
						<p class="text-xs text-muted-foreground">{t(`version.step.${step}_text` as Key)}</p>
					{/if}
				</div>
			</li>
		{/each}
	</ol>
	<p class="text-xs text-muted-foreground">
		{t('version.started', { ago: ago(update.started_at, clock.now) })}
	</p>
</div>
