<!-- Choose mods: searching in CurseForge or by their number. -->
<script lang="ts">
	import { Check, ExternalLink, LoaderCircle, Plus, Search } from '@lucide/svelte';
	import { onMount } from 'svelte';
	import { api, ApiError } from '$lib/api/client';
	import type { ModInfo } from '$lib/api/types';
	import { can } from '$lib/auth.svelte';
	import { Button } from '$lib/components/ui/button';
	import * as Dialog from '$lib/components/ui/dialog';
	import { Input } from '$lib/components/ui/input';
	import { t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';
	import ModLogo from './mod-logo.svelte';

	let {
		chosen,
		onpick,
		onclose
	}: { chosen: number[]; onpick: (mod: ModInfo) => void; onclose: () => void } = $props();

	const SITE = 'https://www.curseforge.com/ark-survival-ascended';

	let words = $state('');
	let number = $state('');
	let found = $state<ModInfo[]>([]);
	let total = $state(0);
	let page = $state(0);
	let busy = $state(false);
	let search = $state(true);
	let latest = 0;
	let timer: ReturnType<typeof setTimeout>;

	async function load(next: number) {
		const asked = ++latest;
		busy = true;
		await attempt(async () => {
			try {
				const path = `/mods/search?q=${encodeURIComponent(words)}&page=${next}`;
				const answer = await api.get<{ mods: ModInfo[]; total: number }>(path);
				if (asked !== latest) return;
				const known = new Set(next ? found.map((mod) => mod.id) : []);
				found = [...(next ? found : []), ...answer.mods.filter((mod) => !known.has(mod.id))];
				total = answer.total;
				page = next;
			} catch (error) {
				if ((error as ApiError).code !== 'no_curseforge_key') throw error;
				search = false;
			}
		});
		if (asked === latest) busy = false;
	}
	onMount(() => {
		void load(0);
		return () => clearTimeout(timer);
	});

	function type() {
		clearTimeout(timer);
		timer = setTimeout(() => void load(0), 400);
	}

	function add(event: SubmitEvent) {
		event.preventDefault();
		const id = Number(number);
		number = '';
		onpick(
			found.find((mod) => mod.id === id) ?? {
				id,
				name: '',
				summary: '',
				author: '',
				url: null,
				logo: null,
				latest: null
			}
		);
	}
</script>

<Dialog.Root open onOpenChange={(open) => !open && onclose()}>
	<Dialog.Content class="flex max-h-[90vh] flex-col overflow-hidden sm:max-w-2xl">
		<Dialog.Header>
			<Dialog.Title>{t('mods.add')}</Dialog.Title>
			<Dialog.Description>{t('mods.add_text')}</Dialog.Description>
		</Dialog.Header>
		<form class="flex items-end gap-2" onsubmit={add}>
			<label class="flex-1 space-y-2 text-sm font-medium">
				<span>{t('mods.number')}</span>
				<Input
					type="number"
					bind:value={number}
					required
					min={1}
					max={4294967295}
					placeholder="929420"
				/>
			</label>
			<Button type="submit" variant="outline"><Plus />{t('mods.add_one')}</Button>
		</form>
		<p class="text-xs text-muted-foreground">
			{t('mods.number_help')}
			<a class="underline" href={SITE} target="_blank" rel="noreferrer">
				curseforge.com <ExternalLink class="inline h-3 w-3" />
			</a>
		</p>
		{#if search}
			<div class="relative">
				<Search class="absolute top-2.5 left-3 h-4 w-4 text-muted-foreground" />
				<Input
					class="pl-9"
					bind:value={words}
					oninput={type}
					maxlength={100}
					aria-label={t('mods.search')}
					placeholder={t('mods.search')}
				/>
			</div>
			<ul class="-mx-2 min-h-40 flex-1 divide-y overflow-y-auto px-2">
				{#each found as mod (mod.id)}
					{@const has = chosen.includes(mod.id)}
					<li class="flex items-center gap-3 py-3">
						<ModLogo {mod} />
						<div class="min-w-0 flex-1">
							<p class="truncate text-sm font-medium">{mod.name}</p>
							<p class="line-clamp-2 text-xs text-muted-foreground">{mod.summary}</p>
						</div>
						<Button
							size="sm"
							variant={has ? 'ghost' : 'outline'}
							disabled={has}
							aria-label={t('mods.add_named', { name: mod.name })}
							onclick={() => onpick(mod)}
						>
							{#if has}<Check />{:else}<Plus />{/if}
						</Button>
					</li>
				{:else}
					{#if !busy}
						<li class="p-8 text-center text-sm text-muted-foreground">{t('mods.nothing')}</li>
					{/if}
				{/each}
				{#if busy}
					<li class="flex justify-center p-4"><LoaderCircle class="h-5 w-5 animate-spin" /></li>
				{:else if found.length < total}
					<li class="flex justify-center p-3">
						<Button variant="ghost" size="sm" onclick={() => load(page + 1)}>
							{t('audit.more')}
						</Button>
					</li>
				{/if}
			</ul>
		{:else}
			<p class="rounded-lg border bg-muted/30 p-4 text-sm">
				{t('mods.no_key')}
				{#if can('settings.manage')}
					<a class="underline" href="/settings?view=curseforge">{t('mods.set_key')}</a>
				{/if}
			</p>
		{/if}
		<Dialog.Footer>
			<Button onclick={onclose}>{t('common.close')}</Button>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
