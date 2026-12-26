<script lang="ts">
	import {
		Archive,
		Cloud,
		CloudDownload,
		Download,
		FolderInput,
		History,
		Trash2
	} from '@lucide/svelte';
	import { onMount } from 'svelte';
	import { api } from '$lib/api/client';
	import type { Backup, Server } from '$lib/api/types';
	import { can } from '$lib/auth.svelte';
	import Empty from '$lib/components/empty.svelte';
	import Field from '$lib/components/field.svelte';
	import Pick from '$lib/components/pick.svelte';
	import Section from '$lib/components/section.svelte';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import { Badge } from '$lib/components/ui/badge';
	import { Button, buttonVariants } from '$lib/components/ui/button';
	import * as Dialog from '$lib/components/ui/dialog';
	import { Input } from '$lib/components/ui/input';
	import { confirm } from '$lib/confirm.svelte';
	import { bytes, date } from '$lib/format';
	import { t } from '$lib/i18n';
	import { attempt, finished, mapName, running } from '$lib/live.svelte';
	import ImportDialog from './import-dialog.svelte';

	let { server }: { server: Server } = $props();

	let list = $state<Backup[] | null>(null);
	let note = $state('');
	let restoring = $state<Backup | null>(null);
	let settings = $state(false);
	let importing = $state(false);
	let busy = $derived(running(server.id) !== undefined);
	let path = $derived(`/servers/${server.id}/backups`);
	let ended = $derived(finished(server.id));

	async function load() {
		await attempt(async () => (list = await api.get<Backup[]>(path)));
	}
	onMount(() => void load());
	let seen: string | undefined;
	$effect(() => {
		if (seen !== undefined && seen !== ended) void load();
		seen = ended;
	});

	async function create(event: SubmitEvent) {
		event.preventDefault();
		if (await attempt(() => api.post(path, { note }))) note = '';
	}

	async function remove(backup: Backup) {
		const yes = await confirm({
			title: t('backups.delete_title', { date: date(backup.created_at) }),
			text: !backup.here
				? t('backups.delete_there', { places: backup.places.join(', ') })
				: backup.places.length
					? t('backups.delete_here', { places: backup.places.join(', ') })
					: t('backups.delete_text'),
			action: t('backups.delete'),
			danger: true
		});
		if (yes && (await attempt(() => api.delete(`${path}/${backup.id}`)))) await load();
	}

	async function restore() {
		const backup = restoring!;
		restoring = null;
		await attempt(() => api.post(`${path}/${backup.id}/restore`, { settings }));
	}

	const KEEP = [3, 5, 10, 20, 30, 50, 100];
	let keep = $derived(
		[...new Set([...KEEP, server.keep_backups])]
			.sort((a, b) => a - b)
			.map((count) => ({ value: String(count), label: t('backups.keep_some', { count }) }))
	);
</script>

<div class="space-y-6">
	<div class="grid gap-6 lg:grid-cols-3">
		{#if can('backups.create', server.id)}
			<div class="lg:col-span-2">
				<Section icon={Archive} title={t('backups.create')} text={t('backups.create_text')}>
					<form class="flex flex-col gap-3 sm:flex-row sm:items-end" onsubmit={create}>
						<div class="flex-1">
							<Field id="note" label={t('backups.note')}>
								<Input
									id="note"
									bind:value={note}
									maxlength={200}
									placeholder={t('backups.note_help')}
								/>
							</Field>
						</div>
						<Button type="submit" disabled={busy}><Archive />{t('backups.create')}</Button>
					</form>
				</Section>
			</div>
		{/if}
		{#if can('backups.restore', server.id)}
			<Section icon={FolderInput} title={t('import.title')} text={t('import.text')}>
				<Button variant="outline" disabled={busy} onclick={() => (importing = true)}>
					<FolderInput />{t('import.choose')}
				</Button>
			</Section>
		{/if}
	</div>

	{#if list?.length === 0}
		<Empty icon={Archive} title={t('backups.none')} text={t('backups.none_text')} />
	{:else if list}
		<Section
			icon={History}
			title={t('server.backups')}
			text={t('backups.total', {
				count: list.length,
				size: bytes(list.reduce((sum, backup) => sum + (backup.here ? backup.size : 0), 0))
			})}
		>
			<ul class="divide-y">
				{#each list as backup (backup.id)}
					<li class="flex flex-wrap items-center gap-x-4 gap-y-2 py-3 first:pt-0 last:pb-0">
						<div class="min-w-0 flex-1 basis-60">
							<p class="flex flex-wrap items-center gap-2 font-medium">
								{date(backup.created_at)}
								<Badge variant={backup.reason === 'manual' ? 'secondary' : 'outline'}>
									{t(`backups.reason.${backup.reason}`)}
								</Badge>
								{#each backup.places as place, index (index)}
									<Badge variant="outline"><Cloud />{place}</Badge>
								{/each}
								{#if !backup.here}
									<Badge
										variant="outline"
										class="border-amber-500/40 text-amber-600 dark:text-amber-500"
									>
										{t('backups.not_here')}
									</Badge>
								{/if}
							</p>
							<p class="text-sm break-words text-muted-foreground">
								{[mapName(backup.map), bytes(backup.size), backup.note].filter(Boolean).join(' · ')}
							</p>
						</div>
						<div class="flex gap-1">
							{#if can('backups.restore', server.id) && !backup.here}
								<Button
									variant="outline"
									size="sm"
									disabled={busy || backup.places.length === 0}
									onclick={() => attempt(() => api.post(`${path}/${backup.id}/fetch`))}
								>
									<CloudDownload />{t('backups.fetch')}
								</Button>
							{:else if can('backups.restore', server.id)}
								<Button
									variant="outline"
									size="sm"
									disabled={busy}
									onclick={() => {
										settings = false;
										restoring = backup;
									}}
								>
									<History />{t('backups.restore')}
								</Button>
							{/if}
							{#if can('backups.download', server.id) && backup.here}
								<a
									class={buttonVariants({ variant: 'ghost', size: 'icon' })}
									href={`/api/v1${path}/${backup.id}`}
									download
									aria-label={t('backups.download')}
									title={t('backups.download')}
								>
									<Download class="h-4 w-4" />
								</a>
							{/if}
							{#if can('backups.delete', server.id)}
								<Button
									variant="ghost"
									size="icon"
									disabled={busy}
									aria-label={t('backups.delete')}
									title={t('backups.delete')}
									onclick={() => remove(backup)}
								>
									<Trash2 />
								</Button>
							{/if}
						</div>
					</li>
				{/each}
			</ul>
		</Section>
	{/if}

	{#if can('servers.edit', server.id)}
		<div class="max-w-md">
			<Field id="keep" label={t('backups.keep')} help={t('backups.keep_help')}>
				<Pick
					id="keep"
					value={String(server.keep_backups)}
					options={keep}
					onchange={(value) =>
						attempt(
							() => api.patch(`/servers/${server.id}`, { keep_backups: Number(value) }),
							t('common.saved')
						)}
				/>
			</Field>
		</div>
	{/if}
</div>

<Dialog.Root bind:open={() => restoring !== null, (open) => !open && (restoring = null)}>
	{#if restoring}
		<Dialog.Content>
			<Dialog.Header>
				<Dialog.Title>
					{t('backups.restore_title', { date: date(restoring.created_at) })}
				</Dialog.Title>
				<Dialog.Description>{t('backups.restore_text')}</Dialog.Description>
			</Dialog.Header>
			{#if server.phase !== 'stopped' && server.phase !== 'crashed'}
				<p class="rounded-lg border border-amber-500/40 bg-amber-500/10 p-3 text-sm">
					{t('backups.restore_running')}
				</p>
			{/if}
			{#if restoring.map !== server.map}
				<p class="rounded-lg border border-amber-500/40 bg-amber-500/10 p-3 text-sm">
					{t('backups.restore_map', {
						map: mapName(restoring.map),
						current: mapName(server.map)
					})}
				</p>
			{/if}
			<ToggleRow
				label={t('backups.restore_settings')}
				help={t('backups.restore_settings_help')}
				bind:checked={settings}
			/>
			<Dialog.Footer>
				<Button variant="outline" onclick={() => (restoring = null)}>{t('common.cancel')}</Button>
				<Button onclick={restore}><History />{t('backups.restore')}</Button>
			</Dialog.Footer>
		</Dialog.Content>
	{/if}
</Dialog.Root>

{#if importing}<ImportDialog {server} onclose={() => (importing = false)} />{/if}
