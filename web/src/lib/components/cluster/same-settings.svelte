<script lang="ts">
	import { api } from '$lib/api/client';
	import type { Server } from '$lib/api/types';
	import { can } from '$lib/auth.svelte';
	import Field from '$lib/components/field.svelte';
	import Pick from '$lib/components/pick.svelte';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import { Button } from '$lib/components/ui/button';
	import * as Dialog from '$lib/components/ui/dialog';
	import { t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';

	let { servers, onclose }: { servers: Server[]; onclose: () => void } = $props();

	// svelte-ignore state_referenced_locally
	let from = $state(servers[0].id);
	let mods = $state(true);
	let sending = $state(false);
	let others = $derived(servers.filter((server) => server.id !== from));

	async function save(event: SubmitEvent) {
		event.preventDefault();
		sending = true;
		const to = others.map((server) => server.id);
		const done = await attempt(
			() => api.post(`/servers/${from}/settings/copy`, { to, mods }),
			t('common.saved')
		);
		sending = false;
		if (done) onclose();
	}
</script>

<Dialog.Root open onOpenChange={(open) => !open && onclose()}>
	<Dialog.Content>
		<form class="space-y-5" onsubmit={save}>
			<Dialog.Header>
				<Dialog.Title>{t('clusters.same')}</Dialog.Title>
				<Dialog.Description>{t('clusters.same_text')}</Dialog.Description>
			</Dialog.Header>
			<Field id="same-from" label={t('clusters.same_from')}>
				<Pick
					id="same-from"
					bind:value={from}
					options={servers.map((server) => ({ value: server.id, label: server.name }))}
				/>
			</Field>
			{#if others.every((server) => can('mods.edit', server.id))}
				<ToggleRow label={t('clusters.same_mods')} bind:checked={mods} />
			{/if}
			<p class="rounded-lg border border-amber-500/40 bg-amber-500/10 p-3 text-sm">
				{t('clusters.same_warning', { names: others.map((server) => server.name).join(', ') })}
			</p>
			<Dialog.Footer>
				<Button type="button" variant="outline" onclick={onclose}>{t('common.cancel')}</Button>
				<Button type="submit" disabled={sending}>{t('clusters.same_action')}</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
