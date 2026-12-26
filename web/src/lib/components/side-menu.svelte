<!-- Parts of a page, in groups: a menu at the side, or a list when there is no room. -->
<script lang="ts" module>
	import type { Option } from '$lib/components/pick.svelte';

	export interface MenuGroup {
		name: string;
		views: (Option & { mono?: boolean; changed?: boolean })[];
	}
</script>

<script lang="ts">
	import type { Snippet } from 'svelte';
	import Pick from '$lib/components/pick.svelte';
	import { Button } from '$lib/components/ui/button';
	import { t } from '$lib/i18n';

	let {
		label,
		groups,
		view,
		onchange,
		children
	}: {
		label: string;
		groups: MenuGroup[];
		view: string;
		onchange: (view: string) => void;
		children: Snippet;
	} = $props();
</script>

<div class="flex flex-col gap-6 xl:flex-row xl:items-start">
	<Pick
		class="w-full xl:hidden"
		{label}
		bind:value={() => view, onchange}
		options={groups.flatMap(({ views }) => views)}
	/>
	<nav class="sticky top-6 hidden w-48 shrink-0 space-y-5 xl:block" aria-label={label}>
		{#each groups as { name, views } (name)}
			<div class="space-y-1">
				<p class="px-3 text-xs font-medium text-muted-foreground">{name}</p>
				{#each views as { value, label, mono, changed } (value)}
					<Button
						variant={view === value ? 'secondary' : 'ghost'}
						size="sm"
						aria-current={view === value ? 'page' : undefined}
						class="w-full justify-start {mono ? 'font-mono text-[11px]' : ''}"
						onclick={() => onchange(value)}
					>
						{label}
						{#if changed}
							<span
								class="ml-auto h-2 w-2 rounded-full bg-teal-500"
								role="img"
								aria-label={t('save.pending')}
								title={t('save.pending')}
							></span>
						{/if}
					</Button>
				{/each}
			</div>
		{/each}
	</nav>
	<div class="min-w-0 flex-1 space-y-6">{@render children()}</div>
</div>
