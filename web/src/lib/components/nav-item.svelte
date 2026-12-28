<script lang="ts">
	import type { Component, Snippet } from 'svelte';
	import { page } from '$app/state';
	import * as Sidebar from '$lib/components/ui/sidebar';

	let {
		href,
		icon: Icon,
		label,
		badge,
		exact = false,
		highlight = false,
		children
	}: {
		href: string;
		icon?: Component;
		label: string;
		badge?: number;
		exact?: boolean;
		/** Something to look at. */
		highlight?: boolean;
		/** In place of the icon. */
		children?: Snippet;
	} = $props();

	const menu = Sidebar.useSidebar();
	let active = $derived(exact ? page.url.pathname === href : page.url.pathname.startsWith(href));
</script>

<Sidebar.MenuItem>
	<Sidebar.MenuButton isActive={active}>
		{#snippet child({ props })}
			<a {href} {...props} title={label} onclick={() => menu.setOpenMobile(false)}>
				{#if Icon}<Icon class={highlight ? 'text-primary' : ''} />{/if}
				{@render children?.()}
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
