<script lang="ts">
	import { goto } from '$app/navigation';
	import { onMount } from 'svelte';
	import { api } from '$lib/api/client';
	import type { Catalog, Server } from '$lib/api/types';
	import { can } from '$lib/auth.svelte';
	import Field from '$lib/components/field.svelte';
	import Pick from '$lib/components/pick.svelte';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import { Button } from '$lib/components/ui/button';
	import * as Dialog from '$lib/components/ui/dialog';
	import { Input } from '$lib/components/ui/input';
	import { t } from '$lib/i18n';
	import { attempt, clusterName, loadCatalog, mapName } from '$lib/live.svelte';

	let { server, onclose }: { server: Server; onclose: () => void } = $props();

	// svelte-ignore state_referenced_locally
	let name = $state(t('copy.default_name', { name: server.name }).slice(0, 63));
	// svelte-ignore state_referenced_locally
	let map = $state(server.map);
	let world = $state(false);
	let lists = $state(true);
	let tasks = $state(true);
	let sending = $state(false);
	let catalog = $state<Catalog | null>(null);
	let same = $derived(map === server.map);
	let cluster = $derived(clusterName(server.cluster));

	onMount(() => void attempt(async () => (catalog = await loadCatalog())));

	async function save(event: SubmitEvent) {
		event.preventDefault();
		sending = true;
		await attempt(async () => {
			const made = await api.post<Server>(`/servers/${server.id}/copy`, {
				name,
				...(same ? {} : { map }),
				world: world && same,
				lists: lists && can('servers.edit', server.id),
				tasks: tasks && can('tasks.edit', server.id)
			});
			onclose();
			await goto(`/servers/${made.id}`);
		}, t('copy.done'));
		sending = false;
	}
</script>

<Dialog.Root open onOpenChange={(open) => !open && onclose()}>
	<Dialog.Content class="max-h-[90dvh] overflow-y-auto">
		<form class="space-y-5" onsubmit={save}>
			<Dialog.Header>
				<Dialog.Title>{t('copy.title', { name: server.name })}</Dialog.Title>
				<Dialog.Description>{t('copy.text')}</Dialog.Description>
			</Dialog.Header>
			<Field id="copy-name" label={t('options.name')}>
				<Input id="copy-name" bind:value={name} maxlength={63} required />
			</Field>
			<Field id="copy-map" label={t('server.map')}>
				<Pick
					id="copy-map"
					bind:value={map}
					options={[
						...(server.map_mod === null ? [] : [{ value: server.map, label: mapName(server.map) }]),
						...(catalog?.maps ?? []).map((other) => ({ value: other.id, label: other.name }))
					]}
				/>
			</Field>
			<div class="space-y-3">
				{#if can('backups.create', server.id)}
					<ToggleRow
						label={t('copy.world')}
						help={same ? t('copy.world_help') : t('error.other_map')}
						bind:checked={() => world && same, (on) => (world = on)}
						disabled={!same}
					/>
				{/if}
				{#if can('servers.edit', server.id)}
					<ToggleRow label={t('copy.lists')} help={t('copy.lists_help')} bind:checked={lists} />
				{/if}
				{#if can('tasks.edit', server.id)}
					<ToggleRow label={t('copy.tasks')} bind:checked={tasks} />
				{/if}
			</div>
			{#if cluster}
				<p class="text-sm text-muted-foreground">
					{world && same
						? t('copy.leaves_cluster', { name: cluster })
						: t('copy.joins_cluster', { name: cluster })}
				</p>
			{/if}
			<Dialog.Footer>
				<Button type="button" variant="outline" onclick={onclose}>{t('common.cancel')}</Button>
				<Button type="submit" disabled={sending}>{t('copy.action')}</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
