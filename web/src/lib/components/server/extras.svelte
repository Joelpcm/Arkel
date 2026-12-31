<script lang="ts">
	import { ListPlus, Plus, Trash2 } from '@lucide/svelte';
	import { onMount } from 'svelte';
	import { api } from '$lib/api/client';
	import type { Catalog, Extra, Server } from '$lib/api/types';
	import { can } from '$lib/auth.svelte';
	import Field from '$lib/components/field.svelte';
	import Pick from '$lib/components/pick.svelte';
	import SaveBar from '$lib/components/save-bar.svelte';
	import Section from '$lib/components/section.svelte';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import { Textarea } from '$lib/components/ui/textarea';
	import { FILES, parse } from '$lib/extras';
	import { language, t } from '$lib/i18n';
	import { attempt, loadCatalog } from '$lib/live.svelte';

	let { server, dirty = $bindable(false) }: { server: Server; dirty?: boolean } = $props();

	const EXAMPLE = '[ServerSettings]\nOptionName=True';

	let saved = $state<Extra[] | null>(null);
	let rows = $state<Extra[]>([]);
	let catalog = $state<Catalog | null>(null);
	let pasted = $state('');
	let file = $state<string>('user');
	let notes = $state<string[]>([]);
	let path = $derived(`/servers/${server.id}/extras`);
	let editable = $derived(can('config.edit', server.id));

	const same = (a: Extra, b: Extra) =>
		a.file === b.file && a.key.toLowerCase() === b.key.toLowerCase();
	let changes = $derived.by((): Extra[] => {
		const before = saved ?? [];
		return [
			...before
				.filter((old) => !rows.some((row) => same(row, old)))
				.map((old) => ({ ...old, value: null })),
			...rows.filter((row) => before.find((old) => same(row, old))?.value !== row.value)
		];
	});
	$effect(() => {
		dirty = changes.length > 0;
	});
	let empty = $derived(rows.some((row) => !row.value?.trim()));

	function set(next: Extra[]) {
		saved = next;
		rows = next.map((row) => ({ ...row }));
	}
	onMount(() =>
		attempt(async () => {
			catalog = await loadCatalog();
			set(await api.get<Extra[]>(path));
		})
	);

	function add() {
		const { found, wrong } = parse(pasted, file as Extra['file']);
		notes = wrong.map(({ line, why }) => t(`extras.wrong_${why}`, { line }));
		for (const extra of found) {
			const known = catalog?.settings.find(
				(setting) => setting.key.toLowerCase() === extra.key.toLowerCase()
			);
			if (known) {
				notes.push(t('extras.known', { key: extra.key, name: known.label[language.current] }));
				continue;
			}
			const old = rows.find((row) => same(row, extra));
			if (old) old.value = extra.value;
			else rows.push(extra);
		}
		if (notes.length === 0) pasted = '';
	}

	async function save() {
		await attempt(async () => set(await api.patch<Extra[]>(path, changes)), t('common.saved'));
	}
</script>

<Section icon={ListPlus} title={t('config.extras')} text={t('extras.text')}>
	{#if saved}
		<div class="divide-y">
			{#each rows as row, index (row.file + row.key)}
				<div class="flex flex-col gap-2 py-3 sm:flex-row sm:items-center sm:gap-6">
					<label for="extra-{index}" class="min-w-0 flex-1">
						<span class="block font-mono text-sm break-all">{row.key}</span>
						<span class="text-xs text-muted-foreground">{FILES[row.file]}</span>
					</label>
					<div class="flex w-full items-center gap-1 sm:w-56">
						<Input
							id="extra-{index}"
							maxlength={1000}
							disabled={!editable}
							bind:value={() => row.value ?? '', (value) => (row.value = value)}
						/>
						<Button
							variant="ghost"
							size="icon"
							disabled={!editable}
							title={t('extras.remove')}
							aria-label="{t('extras.remove')}: {row.key}"
							onclick={() => (rows = rows.filter((other) => other !== row))}
						>
							<Trash2 />
						</Button>
					</div>
				</div>
			{:else}
				<p class="py-6 text-center text-sm text-muted-foreground">{t('extras.none')}</p>
			{/each}
		</div>
		{#if editable}
			<div class="mt-4 space-y-4 border-t pt-4">
				<Field id="extra-paste" label={t('extras.paste')} help={t('extras.paste_help')}>
					<Textarea
						id="extra-paste"
						rows={3}
						class="font-mono"
						spellcheck={false}
						placeholder={EXAMPLE}
						bind:value={pasted}
					/>
				</Field>
				<div class="flex flex-col gap-3 sm:flex-row sm:items-end">
					<div class="flex-1">
						<Field id="extra-file" label={t('extras.file')} help={t('extras.file_help')}>
							<Pick
								id="extra-file"
								bind:value={file}
								options={Object.entries(FILES).map(([value, label]) => ({ value, label }))}
							/>
						</Field>
					</div>
					<Button variant="outline" disabled={!pasted.trim()} onclick={add}>
						<Plus />{t('extras.add')}
					</Button>
				</div>
				{#if notes.length}
					<ul
						class="space-y-1 rounded-lg border border-warn/40 bg-warn/10 p-3 text-sm"
						role="status"
					>
						{#each notes as note, index (index)}<li class="break-words">{note}</li>{/each}
					</ul>
				{/if}
			</div>
		{/if}
	{/if}
</Section>
<SaveBar
	{dirty}
	blocked={empty ? t('extras.empty') : ''}
	onsave={save}
	ondiscard={() => set(saved ?? [])}
/>
