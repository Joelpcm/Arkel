<script lang="ts">
	import { FileCog, TriangleAlert } from '@lucide/svelte';
	import { onMount } from 'svelte';
	import { toast } from 'svelte-sonner';
	import { ApiError, api } from '$lib/api/client';
	import type { FileText, Server } from '$lib/api/types';
	import { can } from '$lib/auth.svelte';
	import CodeEditor from '$lib/components/code-editor.svelte';
	import SaveBar from '$lib/components/save-bar.svelte';
	import { Button } from '$lib/components/ui/button';
	import { t } from '$lib/i18n';
	import { check } from '$lib/ini';
	import { attempt } from '$lib/live.svelte';

	let {
		server,
		file,
		dirty = $bindable(false)
	}: { server: Server; file: 'user' | 'game'; dirty?: boolean } = $props();

	let saved = $state<FileText | null>(null);
	let text = $state('');
	let live = $state<string | null>(null);
	let editor = $state<ReturnType<typeof CodeEditor>>();
	let path = $derived(`/servers/${server.id}/files/${file}`);
	let warnings = $derived(check(text));
	let editable = $derived(can('config.edit', server.id));

	async function load() {
		saved = await api.get<FileText>(path);
		text = saved.content;
	}
	onMount(() => void attempt(load));
	$effect(() => {
		dirty = editable && saved !== null && text !== saved.content;
	});

	async function save() {
		try {
			saved = await api.put<FileText>(path, { content: text, revision: saved!.revision });
			text = saved.content;
			toast.success(t('common.saved'));
		} catch (error) {
			const changed = error instanceof ApiError && error.code === 'changed';
			toast.error((error as Error).message, {
				duration: changed ? 20000 : 6000,
				action: changed
					? { label: t('config.reload'), onClick: () => void attempt(load) }
					: undefined
			});
		}
	}

	async function toggleLive() {
		if (live !== null) {
			live = null;
			return;
		}
		try {
			live = (await api.get<FileText>(`${path}?live=true`)).content;
		} catch (error) {
			const missing = error instanceof ApiError && error.status === 404;
			toast.info(missing ? t('config.live_none') : (error as Error).message);
		}
	}
</script>

<div class="space-y-4">
	<div class="flex flex-wrap items-center justify-between gap-3">
		<p class="max-w-2xl text-sm text-muted-foreground">
			{live === null ? t('config.file_help') : t('config.live_text')}
		</p>
		<Button variant={live === null ? 'outline' : 'default'} onclick={toggleLive}>
			<FileCog />{t('config.live')}
		</Button>
	</div>
	{#if live !== null}
		{#key live}<CodeEditor value={live} readonly label={t('config.live')} />{/key}
	{:else if saved}
		<CodeEditor
			bind:this={editor}
			bind:value={text}
			readonly={!editable}
			label={file === 'user' ? 'GameUserSettings.ini' : 'Game.ini'}
		/>
		{#if warnings.length}
			<ul class="space-y-1 rounded-lg border border-amber-500/40 bg-amber-500/10 p-3 text-sm">
				{#each warnings.slice(0, 8) as warning (warning.line)}
					<li>
						<button type="button" class="text-left" onclick={() => editor?.goTo(warning.line)}>
							<TriangleAlert class="mr-1 inline h-4 w-4 text-amber-500" />
							<span class="font-medium underline">{t('config.line', { line: warning.line })}</span>
							{t(`config.warn_${warning.kind}`, { key: warning.key ?? '' })}
						</button>
					</li>
				{/each}
			</ul>
		{/if}
		<SaveBar {dirty} onsave={save} ondiscard={() => (text = saved!.content)} />
	{/if}
</div>
