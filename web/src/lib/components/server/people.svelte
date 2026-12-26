<script lang="ts">
	import {
		Ban,
		Crown,
		EllipsisVertical,
		ListChecks,
		Search,
		UserPlus,
		UserX,
		Users
	} from '@lucide/svelte';
	import { api } from '$lib/api/client';
	import type { KnownPlayer, PlayerLists, Server } from '$lib/api/types';
	import { can } from '$lib/auth.svelte';
	import { clock } from '$lib/clock.svelte';
	import CopyButton from '$lib/components/copy-button.svelte';
	import Section from '$lib/components/section.svelte';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import { Badge } from '$lib/components/ui/badge';
	import { Button } from '$lib/components/ui/button';
	import * as Menu from '$lib/components/ui/dropdown-menu';
	import { Input } from '$lib/components/ui/input';
	import { confirm } from '$lib/confirm.svelte';
	import { ago, date, duration } from '$lib/format';
	import { t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';
	import ListDialog, { type ListChange, type ListName } from './list-dialog.svelte';

	let { server }: { server: Server } = $props();

	const LISTS = { banned: Ban, allowed: ListChecks, admins: Crown };
	const NAMES = Object.keys(LISTS) as ListName[];
	/** How many to show at first: some servers have known thousands. */
	const PAGE = 50;

	let lists = $state<PlayerLists | null>(null);
	let shown = $state<'known' | ListName>('known');
	let search = $state('');
	let count = $state(PAGE);
	let changing = $state<ListChange | null>(null);
	let online = $derived(server.players.map((player) => player.id));
	const allowed = (list: ListName) =>
		can(list === 'admins' ? 'servers.edit' : 'console.command', server.id);
	let exclusive = $derived(server.extra_args.includes('-exclusivejoin'));

	async function load() {
		await attempt(
			async () => (lists = await api.get<PlayerLists>(`/servers/${server.id}/players`))
		);
	}
	$effect(() => {
		void online.join();
		void load();
	});

	$effect(() => {
		void [shown, search];
		count = PAGE;
	});

	interface Row {
		id: string;
		name: string;
		known?: KnownPlayer;
	}
	let rows = $derived.by<Row[]>(() => {
		if (!lists) return [];
		const known = Object.fromEntries(lists.known.map((player) => [player.id, player]));
		const all: Row[] =
			shown === 'known'
				? lists.known.map((player) => ({ id: player.id, name: player.name, known: player }))
				: lists[shown].map((id) => ({
						id,
						name: known[id]?.name ?? lists!.names[id] ?? t('players.unknown'),
						known: known[id]
					}));
		const wanted = search.trim().toLowerCase();
		return all
			.filter((row) => row.name.toLowerCase().includes(wanted) || row.id.includes(wanted))
			.sort((a, b) => Number(online.includes(b.id)) - Number(online.includes(a.id)));
	});

	async function kick(player: Row) {
		const yes = await confirm({
			title: t('players.kick_title', { name: player.name }),
			text: t('players.kick_text'),
			action: t('players.kick'),
			danger: true
		});
		if (!yes) return;
		const command = `KickPlayer ${player.id}`;
		await attempt(() => api.post(`/servers/${server.id}/command`, { command }), t('players.done'));
	}

	async function setExclusive(on: boolean) {
		const others = server.extra_args.filter((arg) => arg !== '-exclusivejoin');
		await attempt(
			() =>
				api.patch(`/servers/${server.id}`, {
					extra_args: on ? [...others, '-exclusivejoin'] : others
				}),
			t('common.saved')
		);
	}
</script>

<div class="space-y-6">
	{#snippet add()}
		{#if shown !== 'known' && allowed(shown)}
			{@const list = shown}
			<Button variant="outline" onclick={() => (changing = { list, on: true })}>
				<UserPlus />{t('players.add')}
			</Button>
		{/if}
	{/snippet}

	{#if lists}
		<Section
			icon={Users}
			title={t('players.title')}
			text={t(`players.${shown}_help`)}
			actions={add}
		>
			<div class="space-y-4">
				<div class="flex flex-wrap items-center gap-2">
					<div class="flex flex-wrap gap-1.5" role="group" aria-label={t('players.title')}>
						{#each ['known', ...NAMES] as const as name (name)}
							<Button
								size="sm"
								variant={shown === name ? 'default' : 'outline'}
								aria-pressed={shown === name}
								onclick={() => (shown = name)}
							>
								{t(`players.${name}`)}
								<span class="tabular-nums opacity-70">{lists[name].length}</span>
							</Button>
						{/each}
					</div>
					<div class="relative w-full sm:ml-auto sm:w-64">
						<Search class="absolute top-2.5 left-3 h-4 w-4 text-muted-foreground" />
						<Input
							class="pl-9"
							bind:value={search}
							placeholder={t('players.search')}
							aria-label={t('players.search')}
						/>
					</div>
				</div>

				{#if shown === 'allowed'}
					<ToggleRow
						label={t('players.exclusive')}
						help={exclusive && lists.allowed.length === 0
							? t('error.nobody_allowed')
							: t('players.exclusive_help')}
						checked={exclusive}
						disabled={!can('servers.edit', server.id) || (!exclusive && lists.allowed.length === 0)}
						onchange={setExclusive}
					/>
				{/if}

				<ul class="divide-y">
					{#each rows.slice(0, count) as row (row.id)}
						{@const here = online.includes(row.id)}
						<li class="flex items-center gap-3 py-3">
							<span
								class="flex h-9 w-9 shrink-0 items-center justify-center rounded-full bg-muted text-sm font-semibold uppercase {here
									? 'ring-2 ring-green-500'
									: ''}"
								aria-hidden="true"
							>
								{row.name.slice(0, 1)}
							</span>
							<div class="min-w-0 flex-1">
								<p class="flex flex-wrap items-center gap-2 font-medium">
									<span class="truncate">{row.name}</span>
									{#each NAMES.filter((name) => lists?.[name].includes(row.id)) as name (name)}
										{@const Icon = LISTS[name]}
										<Badge variant={name === 'banned' ? 'destructive' : 'secondary'}>
											<Icon />{t(`players.badge.${name}`)}
										</Badge>
									{/each}
								</p>
								<p class="text-xs text-muted-foreground">
									{#if row.known}
										<span title={date(row.known.last_at)}>
											{here ? t('players.here') : ago(row.known.last_at, clock.now)}
										</span>
										· {t('players.played', { time: duration(row.known.played) })}
										· {row.known.visits === 1
											? t('players.visit')
											: t('players.visits', { count: row.known.visits })}
									{:else}
										<span class="font-mono break-all">{row.id}</span>
									{/if}
								</p>
							</div>
							<CopyButton text={row.id} />
							{#if NAMES.some(allowed)}
								<Menu.Root>
									<Menu.Trigger>
										{#snippet child({ props })}
											<Button
												variant="ghost"
												size="icon"
												{...props}
												aria-label="{t('power.more')}: {row.name}"
											>
												<EllipsisVertical />
											</Button>
										{/snippet}
									</Menu.Trigger>
									<Menu.Content align="end">
										{#if here && allowed('banned')}
											<Menu.Item onclick={() => kick(row)}><UserX />{t('players.kick')}</Menu.Item>
										{/if}
										{#each NAMES.filter(allowed) as list (list)}
											{@const on = !lists[list].includes(row.id)}
											{@const Icon = LISTS[list]}
											<Menu.Item
												variant={list === 'banned' && on ? 'destructive' : 'default'}
												onclick={() => (changing = { list, on, player: row })}
											>
												<Icon />{t(`players.${list}_${on ? 'on' : 'off'}`)}
											</Menu.Item>
										{/each}
									</Menu.Content>
								</Menu.Root>
							{/if}
						</li>
					{:else}
						<li class="py-8 text-center text-sm text-muted-foreground">
							{search ? t('players.not_found') : t(`players.${shown}_none`)}
						</li>
					{/each}
				</ul>
				{#if rows.length > count}
					<div class="flex justify-center">
						<Button variant="ghost" size="sm" onclick={() => (count += PAGE * 2)}>
							{t('rules.show_more', { count: rows.length - count })}
						</Button>
					</div>
				{/if}
			</div>
		</Section>
	{/if}
</div>

{#if changing}
	<ListDialog
		{server}
		change={changing}
		known={lists?.known}
		onclose={(done) => {
			changing = null;
			if (done) void load();
		}}
	/>
{/if}
