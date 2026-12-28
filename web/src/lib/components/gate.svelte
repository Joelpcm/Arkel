<!-- The door of the panel, for who has no session: the island on a side and the form on the other. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { language, setLanguage, t } from '$lib/i18n';
	import Landscape from './landscape.svelte';

	let { title, children }: { title: string; children: Snippet } = $props();
</script>

<div class="flex min-h-screen flex-col bg-background lg:grid lg:grid-cols-[minmax(0,1fr)_30rem]">
	<Landscape map="TheIsland" phase="running" class="flex h-44 shrink-0 sm:h-64 lg:h-auto">
		<div class="flex w-full flex-col justify-end p-5 sm:p-8 lg:p-12">
			<p class="flex items-center gap-3">
				<img src="/icon.svg" alt="" class="h-9 w-9 lg:h-12 lg:w-12" />
				<span class="wide text-3xl font-semibold lg:text-5xl">Arkel</span>
			</p>
			<p class="mt-2 max-w-[70%] text-sm text-white/85 lg:text-lg">{t('app.tagline')}</p>
		</div>
	</Landscape>
	<main class="flex flex-1 flex-col justify-center p-5 sm:mx-auto sm:w-full sm:max-w-md lg:p-10">
		<h1 class="mb-6 text-xl font-semibold text-balance">{title}</h1>
		{@render children()}
		<div class="mt-8 flex gap-4 text-sm">
			{#each [['es', 'Español'], ['en', 'English']] as const as [value, name] (value)}
				<button
					type="button"
					class={language.current === value
						? 'font-semibold'
						: 'text-muted-foreground hover:text-foreground'}
					onclick={() => setLanguage(value)}
				>
					{name}
				</button>
			{/each}
		</div>
	</main>
</div>
