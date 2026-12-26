<script lang="ts">
	import { api } from '$lib/api/client';
	import type { Cluster } from '$lib/api/types';
	import Field from '$lib/components/field.svelte';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import { Button } from '$lib/components/ui/button';
	import * as Dialog from '$lib/components/ui/dialog';
	import { Input } from '$lib/components/ui/input';
	import { t } from '$lib/i18n';
	import { attempt, clusterName, live, mapName } from '$lib/live.svelte';

	let { cluster, onclose }: { cluster: Cluster | null; onclose: () => void } = $props();

	// The dialog opens again for each cluster.
	// svelte-ignore state_referenced_locally
	let name = $state(cluster?.name ?? '');
	let members = $state(
		live.servers
			.filter((server) => cluster && server.cluster === cluster.id)
			.map((server) => server.id)
	);

	async function save(event: SubmitEvent) {
		event.preventDefault();
		const body = { name, servers: $state.snapshot(members) };
		const done = await attempt(
			() => (cluster ? api.put(`/clusters/${cluster.id}`, body) : api.post('/clusters', body)),
			t('common.saved')
		);
		if (done) onclose();
	}

	/** Say when choosing a map takes it out of another cluster. */
	function detail(map: string, other: string | null): string {
		const elsewhere = other && other !== cluster?.id ? clusterName(other) : undefined;
		return elsewhere ? `${map}. ${t('clusters.other', { name: elsewhere })}` : map;
	}
</script>

<Dialog.Root open onOpenChange={(open) => !open && onclose()}>
	<Dialog.Content class="max-h-[90vh] overflow-y-auto">
		<form class="space-y-5" onsubmit={save}>
			<Dialog.Header>
				<Dialog.Title>{cluster ? cluster.name : t('clusters.new')}</Dialog.Title>
				<Dialog.Description>{t('clusters.none_text')}</Dialog.Description>
			</Dialog.Header>
			<Field id="cluster-name" label={t('clusters.name')} help={t('clusters.name_help')}>
				<Input id="cluster-name" bind:value={name} required maxlength={63} autocomplete="off" />
			</Field>
			<div class="space-y-2" role="group" aria-label={t('clusters.members')}>
				<p class="text-sm font-medium">{t('clusters.members')}</p>
				{#each live.servers as server (server.id)}
					<ToggleRow
						label={server.name}
						help={detail(mapName(server.map), server.cluster)}
						checked={members.includes(server.id)}
						onchange={(on) =>
							(members = on
								? [...members, server.id]
								: members.filter((other) => other !== server.id))}
					/>
				{/each}
				<p class="text-xs text-muted-foreground">{t('clusters.members_help')}</p>
			</div>
			<Dialog.Footer>
				<Button type="button" variant="outline" onclick={onclose}>{t('common.cancel')}</Button>
				<Button type="submit">{t('common.save')}</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
