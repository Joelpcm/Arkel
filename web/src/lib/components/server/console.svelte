<script lang="ts">
	import {
		ArrowDownToLine,
		CornerDownLeft,
		Download,
		ListPlus,
		Save,
		Search,
		Terminal
	} from '@lucide/svelte';
	import { onMount, tick } from 'svelte';
	import { api } from '$lib/api/client';
	import type { Server } from '$lib/api/types';
	import { can } from '$lib/auth.svelte';
	import Pick from '$lib/components/pick.svelte';
	import { Button } from '$lib/components/ui/button';
	import * as Card from '$lib/components/ui/card';
	import * as Menu from '$lib/components/ui/dropdown-menu';
	import { Input } from '$lib/components/ui/input';
	import { COMMANDS, isNoise, readLine, type Command, type Level } from '$lib/commands';
	import { t } from '$lib/i18n';
	import { attempt, consoleLines, echo, running, watchConsole } from '$lib/live.svelte';

	let { server }: { server: Server } = $props();

	const COLOR: Record<Level | 'in' | 'out', string> = {
		error: 'text-red-400',
		warning: 'text-amber-400',
		chat: 'text-sky-300',
		event: 'text-emerald-300',
		panel: 'text-teal-300',
		normal: 'text-zinc-300',
		in: 'text-white font-semibold',
		out: 'text-zinc-100'
	};

	let box = $state<HTMLElement>();
	let field = $state<HTMLInputElement | null>(null);
	let follow = $state(true);
	let query = $state('');
	let show = $state('useful');
	let text = $state('');
	let sending = $state(false);
	let history: string[] = [];
	let position = 0;

	let ready = $derived(server.phase === 'running');
	let commands = $derived(can('console.command', server.id));

	let lines = $derived(
		consoleLines.lines
			.map((line) => ({
				...readLine(line.text),
				...(line.kind && { level: line.kind }),
				seq: line.seq
			}))
			.filter((line) => {
				if (show === 'useful' && isNoise(line.text)) return false;
				if (show === 'chat' && line.level !== 'chat' && line.level !== 'event') return false;
				if (show === 'problems' && line.level !== 'error' && line.level !== 'warning') return false;
				return !query || line.text.toLowerCase().includes(query.toLowerCase());
			})
	);

	// The page makes a new console for each server.
	onMount(() => {
		watchConsole(server.id);
		return () => watchConsole(null);
	});

	$effect(() => {
		void lines.length;
		if (follow) void tick().then(() => box?.scrollTo({ top: box.scrollHeight }));
	});

	function scrolled() {
		if (box) follow = box.scrollHeight - box.scrollTop - box.clientHeight < 40;
	}

	async function run(command: string) {
		sending = true;
		echo(`> ${command}`, 'in');
		follow = true;
		await attempt(async () => {
			const { answer } = await api.post<{ answer: string }>(`/servers/${server.id}/command`, {
				command
			});
			for (const line of (answer || t('console.no_answer')).split('\n')) echo(line, 'out');
		});
		sending = false;
	}

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		const command = text.trim();
		if (!command) return;
		if (history.at(-1) !== command) history.push(command);
		position = history.length;
		text = '';
		await run(command);
		field?.focus();
	}

	function browse(event: KeyboardEvent) {
		if (event.key !== 'ArrowUp' && event.key !== 'ArrowDown') return;
		event.preventDefault();
		position = Math.min(history.length, Math.max(0, position + (event.key === 'ArrowUp' ? -1 : 1)));
		text = history[position] ?? '';
	}

	function choose(command: Command, player?: string) {
		if (!command.argument) return void run(command.name);
		text = `${command.name} ${player ?? ''}`;
		// The menu gives the focus back to its button when it closes.
		setTimeout(() => field?.focus(), 50);
	}
</script>

<Card.Root class="gap-0 overflow-hidden py-0 shadow-lg">
	<div class="flex flex-wrap items-center gap-2 border-b p-3">
		<div class="relative min-w-40 flex-1">
			<Search class="absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 text-muted-foreground" />
			<Input
				type="search"
				class="pl-9"
				placeholder={t('console.search')}
				aria-label={t('console.search')}
				bind:value={query}
			/>
		</div>
		<Pick
			bind:value={show}
			class="w-44"
			label={t('console.show')}
			options={[
				{ value: 'useful', label: t('console.useful') },
				{ value: 'chat', label: t('console.chat') },
				{ value: 'problems', label: t('console.problems') },
				{ value: 'all', label: t('console.all') }
			]}
		/>
		{#if can('servers.power', server.id)}
			<Button
				variant="outline"
				disabled={!ready || !!running(server.id)}
				onclick={() => attempt(() => api.post(`/servers/${server.id}/save`))}
			>
				<Save /><span class="hidden md:inline">{t('console.save')}</span>
			</Button>
		{/if}
		<Button
			variant="outline"
			size="icon"
			href="/api/v1/servers/{server.id}/log"
			download
			title={t('console.download')}
			aria-label={t('console.download')}
		>
			<Download />
		</Button>
	</div>

	<div class="relative">
		<div
			bind:this={box}
			onscroll={scrolled}
			class="h-[55vh] min-h-72 overflow-auto bg-zinc-950 p-3 font-mono text-xs leading-5"
			role="log"
			aria-label={t('server.console')}
		>
			{#each lines as line (line.seq)}
				<div class="flex gap-3 {COLOR[line.level]}">
					{#if line.time}
						<span class="shrink-0 text-zinc-600 select-none">{line.time}</span>
					{/if}
					<span class="min-w-0 break-words whitespace-pre-wrap">{line.text}</span>
				</div>
			{:else}
				<div class="flex h-full flex-col items-center justify-center gap-2 text-zinc-500">
					<Terminal class="h-8 w-8" />
					{query || show !== 'useful' ? t('console.no_match') : t('console.empty')}
				</div>
			{/each}
		</div>
		{#if !follow}
			<Button
				size="sm"
				variant="secondary"
				class="absolute right-5 bottom-3 shadow-lg"
				onclick={() => (follow = true)}
			>
				<ArrowDownToLine />{t('console.follow')}
			</Button>
		{/if}
	</div>

	{#if commands}
		<form onsubmit={submit} class="flex items-center gap-2 border-t p-3">
			<Menu.Root>
				<Menu.Trigger>
					{#snippet child({ props })}
						<Button variant="outline" {...props} type="button" disabled={!ready}>
							<ListPlus /><span class="hidden sm:inline">{t('console.commands')}</span>
						</Button>
					{/snippet}
				</Menu.Trigger>
				<Menu.Content align="start" side="top" class="max-h-96 w-80 overflow-y-auto">
					{#each COMMANDS as command (command.name)}
						{#if command.argument === 'player' && server.players.length}
							<Menu.Sub>
								<Menu.SubTrigger>
									<span>
										<span class="block font-mono text-xs">{command.name}</span>
										<span class="block text-xs text-muted-foreground">
											{t(`command.${command.name}` as 'command.KickPlayer')}
										</span>
									</span>
								</Menu.SubTrigger>
								<Menu.SubContent>
									{#each server.players as player (player.id)}
										<Menu.Item onclick={() => choose(command, player.id)}>{player.name}</Menu.Item>
									{/each}
								</Menu.SubContent>
							</Menu.Sub>
						{:else}
							<Menu.Item onclick={() => choose(command)}>
								<span>
									<span class="block font-mono text-xs">{command.name}</span>
									<span class="block text-xs text-muted-foreground">
										{t(`command.${command.name}` as 'command.KickPlayer')}
									</span>
								</span>
							</Menu.Item>
						{/if}
					{/each}
				</Menu.Content>
			</Menu.Root>
			<Input
				bind:ref={field}
				bind:value={text}
				onkeydown={browse}
				disabled={!ready}
				class="font-mono"
				maxlength={1000}
				autocomplete="off"
				spellcheck="false"
				aria-label={t('console.write')}
				placeholder={ready ? t('console.write') : t('console.not_ready')}
			/>
			<Button type="submit" disabled={!ready || sending || !text.trim()}>
				<CornerDownLeft /><span class="hidden sm:inline">{t('console.send')}</span>
			</Button>
		</form>
	{/if}
</Card.Root>
