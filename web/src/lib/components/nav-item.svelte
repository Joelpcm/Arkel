<script lang="ts">
	import type { Component } from 'svelte';
	import { page } from '$app/state';
	import * as Sidebar from '$lib/components/ui/sidebar';

	let {
		href,
		icon: Icon,
		label,
		badge,
		dot,
		exact = false,
		highlight = false
	}: {
		href: string;
		icon?: Component;
		label: string;
		badge?: number;
		dot?: string;
		exact?: boolean;
		/** Something to look at. */
		highlight?: boolean;
	} = $props();

	const menu = Sidebar.useSidebar();
	let active = $derived(exact ? page.url.pathname === href : page.url.pathname.startsWith(href));
</script>

<Sidebar.MenuItem>
	<Sidebar.MenuButton isActive={active}>
		{#snippet child({ props })}
			<a {href} {...props} title={label} onclick={() => menu.setOpenMobile(false)}>
				{#if Icon}<Icon class={highlight ? 'text-teal-600 dark:text-teal-400' : ''} />{/if}
				{#if dot}<span class="mx-1 h-2 w-2 shrink-0 rounded-full {dot}"></span>{/if}
				<span class="truncate">{label}</span>
				{#if badge}
					<span
						class="ml-auto rounded-md bg-secondary px-1.5 text-xs group-data-[collapsible=icon]:hidden"
					>
						{badge}
					</span>
				{/if}
			</a>
		{/snippet}
	</Sidebar.MenuButton>
</Sidebar.MenuItem>
