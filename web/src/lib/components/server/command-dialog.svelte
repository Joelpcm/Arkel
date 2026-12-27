<!-- Choose a command of the game and fill in what it asks for, with lists to
     pick from instead of ids to copy. -->
<script lang="ts" module>
	import type { GameClasses, Roster } from '$lib/api/types';

	/** Read once for each server while the page is open: it changes little.
	 * Nothing shows it, so it does not need to be reactive. */
	// eslint-disable-next-line svelte/prefer-svelte-reactivity
	const classes = new Map<string, Promise<GameClasses>>();
</script>

<script lang="ts">
	import { ChevronLeft, CornerDownLeft, Play, TriangleAlert } from '@lucide/svelte';
	import { api } from '$lib/api/client';
	import type { Server } from '$lib/api/types';
	import ClassPick from '$lib/components/rules/class-pick.svelte';
	import Field from '$lib/components/field.svelte';
	import SearchPick, { type Choice } from '$lib/components/search-pick.svelte';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import { Button } from '$lib/components/ui/button';
	import * as Command from '$lib/components/ui/command';
	import * as Dialog from '$lib/components/ui/dialog';
	import { Input } from '$lib/components/ui/input';
	import {
		command as find,
		COMMANDS,
		compose,
		GROUPS,
		type Argument,
		type Command as GameCommand
	} from '$lib/commands';
	import { confirm } from '$lib/confirm.svelte';
	import { t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';

	let {
		server,
		start,
		onrun,
		onwrite,
		onclose
	}: {
		server: Server;
		/** A command already chosen, and the EOS id of the player it is for. */
		start?: { name: string; player?: string };
		onrun: (line: string) => Promise<unknown>;
		/** To leave it in the console to change it before sending it. */
		onwrite?: (line: string) => void;
		onclose: () => void;
	} = $props();

	let chosen = $state<GameCommand | null>(null);
	let values = $state<string[]>([]);
	let roster = $state<Roster | null>(null);
	let game = $state<GameClasses | null>(null);
	let busy = $state(false);
	let saving = $state(false);

	let line = $derived(chosen && compose(chosen, values));
	let needs = $derived(new Set((chosen?.args ?? []).map((argument) => argument.kind)));
	let online = $derived(new Set(server.players.map((player) => player.id)));

	// The dialog opens again for each command.
	// svelte-ignore state_referenced_locally
	const first = start && find(start.name);
	if (first) choose(first, start?.player);
	void look();

	async function look() {
		await attempt(async () => {
			roster = await api.get<Roster>(`/servers/${server.id}/roster`);
		});
		// The player chosen before the game had saved them.
		if (start?.player) fill(start.player);
	}

	$effect(() => {
		if (!needs.has('item') && !needs.has('creature')) return;
		let read = classes.get(server.id);
		if (!read) {
			read = api.get<GameClasses>(`/servers/${server.id}/classes`);
			classes.set(server.id, read);
			read.catch(() => classes.delete(server.id));
		}
		read.then((found) => (game = found)).catch(() => (game = {}));
	});

	function choose(command: GameCommand, player?: string) {
		chosen = command;
		values = (command.args ?? []).map((argument) => argument.start ?? '');
		if (player) fill(player);
	}

	/** Put the player in every argument that asks for them. */
	function fill(player: string) {
		const member = roster?.players.find((member) => member.id === player);
		(chosen?.args ?? []).forEach((argument, index) => {
			if (argument.kind === 'player') values[index] = player;
			if (argument.kind === 'number' && member?.number) values[index] = String(member.number);
		});
	}

	/** Whoever is online first, then the rest by name. */
	let people = $derived.by(() => {
		const list = [...(roster?.players ?? [])];
		for (const player of server.players) {
			if (!list.some((member) => member.id === player.id)) {
				list.push({ id: player.id, name: null, number: null, tribe: null, player: player.name });
			}
		}
		return list.sort((a, b) => Number(online.has(b.id)) - Number(online.has(a.id)));
	});

	function title(member: (typeof people)[number]) {
		const name = server.players.find((player) => player.id === member.id)?.name;
		const shown = name ?? member.player;
		if (shown && member.name && member.name !== shown) return `${shown} (${member.name})`;
		return shown ?? member.name ?? member.id;
	}

	function tribeName(id: number | null) {
		if (!id) return '';
		const tribe = roster?.tribes.find((tribe) => tribe.id === id);
		return tribe?.name ?? t('commands.tribe', { id });
	}

	function choices(argument: Argument): Choice[] {
		if (argument.kind === 'tribe') {
			return (roster?.tribes ?? []).map((tribe) => ({
				value: String(tribe.id),
				label: tribe.name ?? t('commands.tribe', { id: tribe.id }),
				detail: String(tribe.id)
			}));
		}
		return people.map((member) => {
			const value =
				argument.kind === 'number' ? String(member.number ?? `none:${member.id}`) : member.id;
			const tribe = tribeName(member.tribe);
			return {
				value,
				key: member.id,
				label: title(member),
				detail:
					argument.kind === 'number' && !member.number
						? t('commands.unsaved')
						: [tribe, argument.kind === 'number' ? member.number : member.id]
								.filter(Boolean)
								.join(' · '),
				mark: online.has(member.id) ? t('commands.online') : undefined,
				disabled: argument.kind === 'number' && !member.number
			};
		});
	}

	/** No number chosen, and somebody online whom the game has not saved yet. */
	let unsaved = $derived(
		Boolean(
			roster &&
			(chosen?.args ?? []).some(
				(argument, index) => argument.kind === 'number' && !values[index]
			) &&
			server.players.some(
				(player) => !roster?.players.find((member) => member.id === player.id)?.number
			)
		)
	);

	async function saveAndLook() {
		saving = true;
		await attempt(() => api.post(`/servers/${server.id}/command`, { command: 'SaveWorld' }));
		await look();
		saving = false;
	}

	async function run() {
		if (!chosen || !line) return;
		if (chosen.danger) {
			const yes = await confirm({
				title: t('commands.danger_title', { name: chosen.name }),
				text: `${t(`command.${chosen.name}` as 'command.KillPlayer')}. ${t('commands.danger_text')}`,
				action: t('commands.run'),
				danger: true
			});
			if (!yes) return;
		}
		busy = true;
		await onrun(line);
		busy = false;
		onclose();
	}

	const ownPlayer = (query: string) => (/^[0-9a-f]{32}$/.test(query) ? query : null);
	const ownNumber = (query: string) => (/^[1-9]\d{0,19}$/.test(query) ? query : null);
	const describe = (name: string) => t(`command.${name}` as 'command.KillPlayer');
	const argumentName = (argument: Argument) => t(`argument.${argument.key}` as 'argument.text');
</script>

<Dialog.Root open onOpenChange={(open) => !open && onclose()}>
	<Dialog.Content class="sm:max-w-lg">
		{#if !chosen}
			<Dialog.Header>
				<Dialog.Title>{t('commands.title')}</Dialog.Title>
				<Dialog.Description>{t('commands.text')}</Dialog.Description>
			</Dialog.Header>
			<Command.Root class="rounded-lg border">
				<Command.Input placeholder={t('commands.search')} />
				<Command.List class="max-h-[50vh]">
					<Command.Empty>{t('commands.nothing')}</Command.Empty>
					{#each GROUPS as group (group)}
						<Command.Group heading={t(`commands.group.${group}`)}>
							{#each COMMANDS.filter((command) => command.group === group) as command (command.name)}
								<Command.Item
									value={`${command.name} ${describe(command.name)}`}
									onSelect={() => choose(command)}
								>
									<span class="min-w-0 flex-1">
										<span class="block font-mono text-xs">{command.name}</span>
										<span class="block text-xs text-muted-foreground">
											{describe(command.name)}
										</span>
									</span>
									{#if command.danger}
										<TriangleAlert class="text-destructive" aria-label={t('commands.danger')} />
									{/if}
								</Command.Item>
							{/each}
						</Command.Group>
					{/each}
				</Command.List>
			</Command.Root>
		{:else}
			<form
				class="space-y-4"
				onsubmit={(event) => {
					event.preventDefault();
					void run();
				}}
			>
				<Dialog.Header>
					<Dialog.Title class="font-mono">{chosen.name}</Dialog.Title>
					<Dialog.Description>{describe(chosen.name)}</Dialog.Description>
				</Dialog.Header>

				{#if unsaved}
					<div
						class="flex flex-col gap-3 rounded-lg border border-amber-500/40 bg-amber-500/10 p-3 text-sm"
					>
						<p>{t('commands.no_number')}</p>
						<Button
							type="button"
							variant="outline"
							size="sm"
							class="self-start"
							disabled={saving}
							onclick={saveAndLook}
						>
							{t('commands.save_and_look')}
						</Button>
					</div>
				{/if}

				{#each chosen.args ?? [] as argument, index (index)}
					{@const id = `argument-${index}`}
					{#if argument.kind === 'yes'}
						<ToggleRow
							label={argumentName(argument)}
							bind:checked={() => values[index] === '1', (on) => (values[index] = on ? '1' : '0')}
						/>
					{:else}
						<Field {id} label={argumentName(argument)}>
							{#if argument.kind === 'player' || argument.kind === 'number' || argument.kind === 'tribe'}
								<SearchPick
									{id}
									title={argumentName(argument)}
									value={values[index]}
									choices={choices(argument)}
									own={argument.kind === 'player' ? ownPlayer : ownNumber}
									onpick={(value) => {
										values[index] = value;
										const member = people.find((member) =>
											argument.kind === 'player'
												? member.id === value
												: String(member.number) === value
										);
										// The other arguments about the same player.
										if (member && argument.kind !== 'tribe') fill(member.id);
									}}
								/>
							{:else if argument.kind === 'item' || argument.kind === 'creature'}
								{@const list =
									argument.kind === 'item'
										? (game?.items ?? []).filter((item) => item.blueprint)
										: (game?.creatures ?? [])}
								<ClassPick
									{id}
									title={argumentName(argument)}
									classes={list}
									disabled={!game}
									value={argument.kind === 'item'
										? (list.find((item) => item.blueprint === values[index])?.class ?? '')
										: values[index]}
									onpick={(name) => {
										const picked = list.find((item) => item.class === name);
										values[index] = argument.kind === 'item' ? (picked?.blueprint ?? '') : name;
									}}
								/>
								{#if game && list.length === 0}
									<p class="text-xs text-muted-foreground">{t('commands.no_classes')}</p>
								{/if}
							{:else if argument.kind === 'whole' || argument.kind === 'decimal'}
								<Input
									{id}
									type="number"
									inputmode={argument.kind === 'whole' ? 'numeric' : 'decimal'}
									min={argument.min}
									max={argument.max}
									step={argument.kind === 'whole' ? 1 : 'any'}
									bind:value={() => values[index], (value) => (values[index] = String(value ?? ''))}
									required
								/>
							{:else if argument.kind === 'time'}
								<Input {id} type="time" bind:value={values[index]} required />
							{:else}
								<Input
									{id}
									bind:value={values[index]}
									maxlength={argument.kind === 'name' ? 60 : 300}
									autocomplete="off"
									required
								/>
							{/if}
						</Field>
					{/if}
				{/each}

				<div class="rounded-lg bg-zinc-950 p-3 font-mono text-xs break-all text-zinc-100">
					{#if line}
						<span class="text-zinc-500 select-none">&gt;&nbsp;</span>{line}
					{:else}
						<span class="text-zinc-500">{t('commands.missing')}</span>
					{/if}
				</div>

				<Dialog.Footer class="gap-2 sm:justify-between">
					<Button type="button" variant="ghost" onclick={() => (chosen = null)}>
						<ChevronLeft />{t('commands.back')}
					</Button>
					<div class="flex flex-col-reverse gap-2 sm:flex-row">
						{#if onwrite}
							<Button
								type="button"
								variant="outline"
								disabled={!line}
								onclick={() => {
									if (line) onwrite(line);
									onclose();
								}}
							>
								<CornerDownLeft />{t('commands.write')}
							</Button>
						{/if}
						<Button
							type="submit"
							variant={chosen.danger ? 'destructive' : 'default'}
							disabled={!line || busy}
						>
							<Play />{t('commands.run')}
						</Button>
					</div>
				</Dialog.Footer>
			</form>
		{/if}
	</Dialog.Content>
</Dialog.Root>
