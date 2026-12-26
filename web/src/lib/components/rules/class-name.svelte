<script lang="ts">
	import type { GameClass } from '$lib/api/types';
	import { label } from '$lib/classes';
	import { t } from '$lib/i18n';

	let { item, changed = false }: { item: GameClass; changed?: boolean } = $props();
</script>

<span class="block min-w-0 text-left">
	<span class="block text-sm font-medium">
		{label(item)}{#if changed}<span
				class="ml-2 inline-block h-2 w-2 rounded-full bg-teal-500 align-middle"
				title={t('settings.changed')}
			></span><span class="sr-only">({t('settings.changed')})</span>{/if}
	</span>
	<span class="block truncate text-xs text-muted-foreground" title={item.class}>
		{item.from}<span
			class="hidden font-mono text-[11px] text-muted-foreground/80 group-hover/row:inline group-has-aria-expanded/row:inline group-data-search/list:inline"
		>
			{item.from ? ' · ' : ''}{item.class}
		</span>&nbsp;
	</span>
</span>
