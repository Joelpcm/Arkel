<script lang="ts">
	import { History } from '@lucide/svelte';
	import { api } from '$lib/api/client';
	import type { Backup, Person, Server } from '$lib/api/types';
	import Field from '$lib/components/field.svelte';
	import Pick from '$lib/components/pick.svelte';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import { Button } from '$lib/components/ui/button';
	import * as Dialog from '$lib/components/ui/dialog';
	import { date } from '$lib/format';
	import { t } from '$lib/i18n';
	import { attempt, mapName } from '$lib/live.svelte';

	let { server, backup, onclose }: { server: Server; backup: Backup; onclose: () => void } =
		$props();

	let what = $state<'all' | Person['kind']>('all');
	let settings = $state(false);
	let people = $state<Person[] | null>(null);
	let chosen = $state('');
	let sending = $state(false);
	let path = $derived(`/servers/${server.id}/backups/${backup.id}`);
	let found = $derived(people?.filter((one) => one.kind === what) ?? []);
	let one = $derived(found.find((other) => other.id === chosen));
	let sameMap = $derived(backup.map === server.map);

	async function choose(value: typeof what) {
		what = value;
		chosen = '';
		if (value === 'all') return;
		if (!people) await attempt(async () => (people = await api.get<Person[]>(`${path}/people`)));
		if (found.length === 1) chosen = found[0].id;
	}

	/** Two characters may have the same name. */
	function label(person: Person): string {
		const name = person.name ?? person.player ?? person.id;
		const more = person.name && person.player !== person.name ? person.player : null;
		const twin = found.some((other) => other.id !== person.id && other.name === person.name);
		const id = twin && name !== person.id ? person.id.slice(-6) : null;
		const gone = person.here ? null : t('restore.gone');
		const rest = [more, id, gone].filter(Boolean).join(', ');
		return rest ? `${name} (${rest})` : name;
	}

	async function restore() {
		sending = true;
		const body = one ? { only: { kind: one.kind, id: one.id } } : { settings };
		if (await attempt(() => api.post(`${path}/restore`, body))) onclose();
		sending = false;
	}
</script>

<Dialog.Root open onOpenChange={(open) => !open && onclose()}>
	<Dialog.Content class="max-h-[90dvh] overflow-y-auto">
		<Dialog.Header>
			<Dialog.Title>{t('backups.restore_title', { date: date(backup.created_at) })}</Dialog.Title>
			<Dialog.Description>{t(`restore.text.${what}`)}</Dialog.Description>
		</Dialog.Header>
		{#if sameMap}
			<Field id="restore-what" label={t('restore.what')}>
				<Pick
					id="restore-what"
					bind:value={() => what, (value) => void choose(value as typeof what)}
					options={(['all', 'player', 'tribe'] as const).map((value) => ({
						value,
						label: t(`restore.what.${value}`)
					}))}
				/>
			</Field>
		{/if}
		{#if what !== 'all' && people}
			{#if found.length}
				<Field id="restore-who" label={t(`restore.who.${what}`)}>
					<Pick
						id="restore-who"
						bind:value={chosen}
						options={found.map((person) => ({ value: person.id, label: label(person) }))}
					/>
				</Field>
			{:else}
				<p class="text-sm text-muted-foreground">{t('restore.nobody')}</p>
			{/if}
		{/if}
		{#if server.phase !== 'stopped' && server.phase !== 'crashed'}
			<p class="rounded-lg border border-amber-500/40 bg-amber-500/10 p-3 text-sm">
				{t('backups.restore_running')}
			</p>
		{/if}
		{#if !sameMap}
			<p class="rounded-lg border border-amber-500/40 bg-amber-500/10 p-3 text-sm">
				{t('backups.restore_map', { map: mapName(backup.map), current: mapName(server.map) })}
			</p>
		{/if}
		{#if what === 'all'}
			<ToggleRow
				label={t('backups.restore_settings')}
				help={t('backups.restore_settings_help')}
				bind:checked={settings}
			/>
		{/if}
		<Dialog.Footer>
			<Button variant="outline" onclick={onclose}>{t('common.cancel')}</Button>
			<Button onclick={restore} disabled={sending || (what !== 'all' && !one)}>
				<History />{t('backups.restore')}
			</Button>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
