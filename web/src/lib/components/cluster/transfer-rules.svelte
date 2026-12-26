<script lang="ts">
	import { onMount } from 'svelte';
	import { api } from '$lib/api/client';
	import { can } from '$lib/auth.svelte';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import { t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';
	import type { Values } from '$lib/presets';

	let { servers }: { servers: string[] } = $props();

	/** ARK has one key to block leaving and another to block arriving. */
	const RULES = [
		['survivors', 'Survivors'],
		['items', 'Items'],
		['dinos', 'Dinos']
	] as const;
	const keys = (kind: string) => [`PreventUpload${kind}`, `PreventDownload${kind}`];

	let all = $state<Values[]>([]);
	let editable = $derived(servers.every((id) => can('config.edit', id)));

	async function load() {
		all = await Promise.all(servers.map((id) => api.get<Values>(`/servers/${id}/settings`)));
	}
	onMount(() => void attempt(load));

	const blocked = (values: Values, kind: string) =>
		keys(kind).some((key) => values[key] === 'True');

	async function change(kind: string, allowed: boolean) {
		const value = allowed ? null : 'True';
		const changes = Object.fromEntries(keys(kind).map((key) => [key, value]));
		await attempt(async () => {
			for (const id of servers) await api.patch(`/servers/${id}/settings`, changes);
		}, t('common.saved'));
		await attempt(load);
	}
</script>

{#if all.length > 0}
	<div class="space-y-2" role="group" aria-label={t('clusters.rules')}>
		<p class="text-sm font-medium">{t('clusters.rules')}</p>
		{#each RULES as [name, kind] (name)}
			{@const count = all.filter((values) => blocked(values, kind)).length}
			<ToggleRow
				label={t(`clusters.${name}`)}
				help={count > 0 && count < all.length ? t('clusters.mixed') : undefined}
				checked={count === 0}
				disabled={!editable}
				onchange={(on) => change(kind, on)}
			/>
		{/each}
		<p class="text-xs text-muted-foreground">{t('clusters.rules_help')}</p>
	</div>
{/if}
