<script lang="ts">
	import { ArrowDown, ArrowUp, Copy, ExternalLink, Plus, Puzzle, Trash2 } from '@lucide/svelte';
	import { onMount } from 'svelte';
	import { api } from '$lib/api/client';
	import type { ModEntry, ModInfo, Server } from '$lib/api/types';
	import { can } from '$lib/auth.svelte';
	import Empty from '$lib/components/empty.svelte';
	import ModDialog from '$lib/components/mods/mod-dialog.svelte';
	import ModLogo from '$lib/components/mods/mod-logo.svelte';
	import Pick from '$lib/components/pick.svelte';
	import SaveBar from '$lib/components/save-bar.svelte';
	import Section from '$lib/components/section.svelte';
	import { Badge } from '$lib/components/ui/badge';
	import { Button } from '$lib/components/ui/button';
	import { t } from '$lib/i18n';
	import { attempt, live } from '$lib/live.svelte';

	let { server }: { server: Server } = $props();

	type Known = ModInfo & Partial<ModEntry>;
	let saved = $state<Known[] | null>(null);
	let list = $state<Known[]>([]);
	let adding = $state(false);
	let path = $derived(`/servers/${server.id}/mods`);
	let editable = $derived(can('mods.edit', server.id));
	const numbers = (mods: Known[]) => mods.filter((mod) => !mod.map).map((mod) => mod.id);
	let dirty = $derived(numbers(list).join() !== numbers(saved ?? []).join());
	let others = $derived(
		live.servers.filter((other) => other.id !== server.id && other.mods.length > 0)
	);

	function use(answer: { mods: ModEntry[] }) {
		saved = answer.mods;
		list = [...answer.mods];
	}
	async function load() {
		await attempt(async () => use(await api.get(path)));
	}
	onMount(() => void load());

	// The game says more about them once it has downloaded them.
	let ready: number | null | undefined;
	$effect(() => {
		const now = server.ready_at;
		if (ready !== undefined && now !== ready && !dirty) void load();
		ready = now;
	});

	async function save() {
		await attempt(
			async () => use(await api.put<{ mods: ModEntry[] }>(path, { mods: numbers(list) })),
			t('common.saved')
		);
	}

	function move(index: number, by: number) {
		const [mod] = list.splice(index, 1);
		list.splice(index + by, 0, mod);
	}

	function add(mods: Known[]) {
		const has = new Set(list.map((mod) => mod.id));
		list.push(...mods.filter((mod) => !has.has(mod.id)));
	}

	async function copy(id: string) {
		await attempt(async () => {
			const { mods } = await api.get<{ mods: ModEntry[] }>(`/servers/${id}/mods`);
			// Only what they are: whether they are downloaded is of the other server.
			add(
				mods
					.filter((mod) => !mod.map)
					.map((mod) => ({ ...mod, installed: undefined, outdated: undefined }))
			);
		});
	}
</script>

<div class="space-y-6 pb-20">
	<Section icon={Puzzle} title={t('mods.title')} text={t('mods.text')}>
		{#snippet actions()}
			{#if editable && list.length > 0}
				<Button onclick={() => (adding = true)}><Plus />{t('mods.add')}</Button>
			{/if}
		{/snippet}
		{#if editable && others.length > 0}
			<div class="mb-4 flex items-center gap-2">
				<Copy class="h-4 w-4 shrink-0 text-muted-foreground" />
				<Pick
					class="w-full sm:w-72"
					label={t('mods.copy')}
					value=""
					onchange={(id) => id && copy(id)}
					options={[
						{ value: '', label: t('mods.copy') },
						...others.map((other) => ({
							value: other.id,
							label: `${other.name} (${other.mods.length})`
						}))
					]}
				/>
			</div>
		{/if}
		<ol class="divide-y rounded-lg border empty:hidden">
			{#each list as mod, index (mod.id)}
				<li class="flex flex-wrap items-center gap-3 p-3">
					<ModLogo {mod} />
					<div class="min-w-0 flex-1 basis-48">
						<p class="flex flex-wrap items-center gap-2 text-sm font-medium">
							{mod.name || t('mods.unnamed', { id: mod.id })}
							{#if mod.url}
								<a
									href={mod.url}
									target="_blank"
									rel="noreferrer"
									aria-label={t('mods.open', { name: mod.name })}
								>
									<ExternalLink class="h-3.5 w-3.5 text-muted-foreground" />
								</a>
							{/if}
							{#if mod.map}<Badge variant="secondary">{t('mods.is_map')}</Badge>{/if}
							{#if mod.outdated}
								<Badge
									class="bg-amber-500/15 text-amber-700 dark:text-amber-400"
									title={t('mods.outdated_help')}
								>
									{t('mods.outdated')}
								</Badge>
							{:else if !mod.installed}
								<Badge variant="outline">{t('mods.pending')}</Badge>
							{/if}
						</p>
						<p class="line-clamp-2 text-xs text-muted-foreground">
							{[mod.name && String(mod.id), mod.author, mod.summary].filter(Boolean).join(' · ')}
						</p>
					</div>
					{#if editable && !mod.map}
						<div class="ml-auto flex">
							<Button
								variant="ghost"
								size="icon"
								disabled={index === 0 || list[index - 1].map}
								title={t('mods.up')}
								aria-label={t('mods.up')}
								onclick={() => move(index, -1)}
							>
								<ArrowUp />
							</Button>
							<Button
								variant="ghost"
								size="icon"
								disabled={index === list.length - 1}
								title={t('mods.down')}
								aria-label={t('mods.down')}
								onclick={() => move(index, 1)}
							>
								<ArrowDown />
							</Button>
							<Button
								variant="ghost"
								size="icon"
								title={t('mods.remove')}
								aria-label={t('mods.remove')}
								onclick={() => list.splice(index, 1)}
							>
								<Trash2 />
							</Button>
						</div>
					{/if}
				</li>
			{/each}
		</ol>
		{#if saved && list.length === 0}
			<Empty icon={Puzzle} title={t('mods.none')} text={t('mods.none_text')}>
				{#if editable}
					<Button onclick={() => (adding = true)}><Plus />{t('mods.add')}</Button>
				{/if}
			</Empty>
		{:else}
			<p class="mt-3 text-xs text-muted-foreground">{t('mods.order_help')}</p>
		{/if}
	</Section>
	<SaveBar {dirty} onsave={save} ondiscard={() => (list = [...(saved ?? [])])} />
</div>

{#if adding}
	<ModDialog
		chosen={list.map((mod) => mod.id)}
		onpick={(mod) => add([mod])}
		onclose={() => (adding = false)}
	/>
{/if}
