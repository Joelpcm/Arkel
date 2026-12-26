<script lang="ts" module>
	export type ListName = 'banned' | 'allowed' | 'admins';
	export interface ListChange {
		list: ListName;
		on: boolean;
		/** Without a player, the dialog asks for one. */
		player?: { id: string; name: string };
	}
</script>

<script lang="ts">
	import { api } from '$lib/api/client';
	import type { Server } from '$lib/api/types';
	import Field from '$lib/components/field.svelte';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import { Button } from '$lib/components/ui/button';
	import * as Dialog from '$lib/components/ui/dialog';
	import { Input } from '$lib/components/ui/input';
	import { t } from '$lib/i18n';
	import { attempt, live } from '$lib/live.svelte';
	import { toast } from 'svelte-sonner';

	let {
		server,
		change,
		known = [],
		onclose
	}: {
		server: Server;
		change: ListChange;
		/** To choose from when the dialog asks for the player. */
		known?: { id: string; name: string }[];
		onclose: (done: boolean) => void;
	} = $props();

	let everywhere = $state(false);
	let written = $state('');
	let id = $derived(change.player?.id ?? written.trim().toLowerCase());
	let key = $derived(`${change.list}_${change.on ? 'on' : 'off'}` as const);
	let valid = $derived(/^[0-9a-f]{32}$/.test(id));

	async function save(event: SubmitEvent) {
		event.preventDefault();
		let failed: string[] = [];
		const done = await attempt(async () => {
			const body = { list: change.list, on: change.on, everywhere };
			({ failed } = await api.put<{ failed: string[] }>(
				`/servers/${server.id}/players/${id}`,
				body
			));
		});
		if (!done) return;
		if (failed.length) toast.error(t('players.failed', { names: failed.join(', ') }));
		else toast.success(t('players.done'));
		onclose(true);
	}
</script>

<Dialog.Root open onOpenChange={(open) => !open && onclose(false)}>
	<Dialog.Content>
		<form class="space-y-5" onsubmit={save}>
			<Dialog.Header>
				<Dialog.Title>
					{t(`players.${key}_title`, { name: change.player?.name ?? t('players.somebody') })}
				</Dialog.Title>
				<Dialog.Description>{t(`players.${key}_text`)}</Dialog.Description>
			</Dialog.Header>
			{#if !change.player}
				<Field id="player" label={t('players.id')} help={t('players.id_help')}>
					<Input
						id="player"
						class="font-mono"
						bind:value={written}
						list="known-players"
						required
						autocomplete="off"
						spellcheck={false}
						placeholder="0002…"
						aria-invalid={written !== '' && !valid}
					/>
					<datalist id="known-players">
						{#each known as player (player.id)}
							<option value={player.id}>{player.name}</option>
						{/each}
					</datalist>
				</Field>
			{/if}
			{#if live.servers.length > 1}
				<ToggleRow
					label={t('players.everywhere')}
					help={t('players.everywhere_help')}
					bind:checked={everywhere}
				/>
			{/if}
			<Dialog.Footer>
				<Button type="button" variant="outline" onclick={() => onclose(false)}>
					{t('common.cancel')}
				</Button>
				<Button
					type="submit"
					variant={change.list === 'banned' && change.on ? 'destructive' : 'default'}
					disabled={!valid}
				>
					{t(`players.${key}`)}
				</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
