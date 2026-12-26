<!-- The chat of the game, to read it and answer without being in it. -->
<script lang="ts">
	import { ArrowDownToLine, MessagesSquare, Search, Send } from '@lucide/svelte';
	import { tick } from 'svelte';
	import { api } from '$lib/api/client';
	import type { ChatMessage, Server } from '$lib/api/types';
	import { can } from '$lib/auth.svelte';
	import Empty from '$lib/components/empty.svelte';
	import { Button } from '$lib/components/ui/button';
	import * as Card from '$lib/components/ui/card';
	import { Input } from '$lib/components/ui/input';
	import { date, day, time } from '$lib/format';
	import { t } from '$lib/i18n';
	import { attempt, live, readChat } from '$lib/live.svelte';

	let { server }: { server: Server } = $props();
	interface Page {
		messages: ChatMessage[];
		more: boolean;
	}

	/** Oldest first. */
	let messages = $state.raw<ChatMessage[] | null>(null);
	let more = $state(false);
	let only = $state(false);
	let words = $state('');
	let wanted = $state('');
	let text = $state('');
	let sending = $state(false);
	let box = $state<HTMLElement>();
	let field = $state<HTMLInputElement | null>(null);
	let follow = $state(true);
	let ready = $derived(server.phase === 'running');

	function path(before?: number): string {
		const all = { players: String(only), q: wanted, before: before ? String(before) : '' };
		const search = new URLSearchParams(Object.entries(all).filter(([, value]) => value));
		return `/servers/${server.id}/chat?${search}`;
	}

	let asked = 0;
	async function load() {
		const turn = ++asked;
		await attempt(async () => {
			const page = await api.get<Page>(path());
			if (turn !== asked) return;
			messages = page.messages.reverse();
			more = page.more;
			follow = true;
		});
	}
	async function loadMore() {
		const [first, turn] = [messages?.[0], asked];
		if (!first || !box) return;
		await attempt(async () => {
			const page = await api.get<Page>(path(first.id));
			if (turn !== asked) return;
			const below = box!.scrollHeight - box!.scrollTop;
			messages = [...page.messages.reverse(), ...messages!];
			more = page.more;
			await tick();
			// What was being read stays where it was.
			box!.scrollTop = box!.scrollHeight - below;
		});
	}

	const matches = (message: ChatMessage) =>
		(!only || message.player !== null) &&
		[message.text, message.player, message.character].some((part) =>
			part?.toLowerCase().includes(wanted.toLowerCase())
		);

	$effect(() => {
		// Some may have been lost while there was no connection.
		void [only, wanted, live.connected];
		void load();
	});
	$effect(() =>
		readChat(server.id, (message) => {
			if (messages && matches(message)) messages = [...messages, message];
		})
	);
	$effect(() => {
		const next = words.trim();
		const timer = setTimeout(() => (wanted = next), 300);
		return () => clearTimeout(timer);
	});
	$effect(() => {
		void messages;
		if (follow) void tick().then(() => box?.scrollTo({ top: box.scrollHeight }));
	});

	async function say(event: SubmitEvent) {
		event.preventDefault();
		if (!text.trim()) return;
		sending = true;
		follow = true;
		const said = text.trim();
		if (await attempt(() => api.post(`/servers/${server.id}/chat`, { text: said }))) text = '';
		sending = false;
		await tick();
		field?.focus();
	}

	/** Whether it needs its own heading: another person, or some time later. */
	function apart(index: number): boolean {
		const [before, now] = [messages![index - 1], messages![index]];
		return (
			!before ||
			before.player !== now.player ||
			before.user !== now.user ||
			now.at - before.at > 300
		);
	}
	const otherDay = (index: number) =>
		index === 0 || day(messages![index].at) !== day(messages![index - 1].at);
</script>

<Card.Root class="gap-0 overflow-hidden py-0 shadow-lg">
	<div class="flex flex-wrap items-center gap-2 border-b p-3">
		<div class="relative min-w-40 flex-1">
			<Search class="absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 text-muted-foreground" />
			<Input
				type="search"
				class="pl-9"
				maxlength={100}
				placeholder={t('chat.search')}
				aria-label={t('chat.search')}
				bind:value={words}
			/>
		</div>
		<Button
			variant={only ? 'secondary' : 'outline'}
			aria-pressed={only}
			onclick={() => (only = !only)}
		>
			{t('chat.only_players')}
		</Button>
	</div>

	<div class="relative">
		<div
			bind:this={box}
			onscroll={() => box && (follow = box.scrollHeight - box.scrollTop - box.clientHeight < 40)}
			class="h-[max(18rem,calc(100dvh-29rem))] overflow-y-auto p-4"
			role="log"
			aria-label={t('server.chat')}
		>
			{#if messages?.length === 0}
				<div class="flex h-full items-center justify-center">
					{#if wanted || only}
						<p class="text-sm text-muted-foreground">{t('chat.nothing')}</p>
					{:else}
						<Empty icon={MessagesSquare} title={t('chat.none')} text={t('chat.none_text')} />
					{/if}
				</div>
			{:else if messages}
				{#if more}
					<div class="flex justify-center pb-2">
						<Button variant="ghost" size="sm" onclick={loadMore}>{t('chat.older')}</Button>
					</div>
				{/if}
				<ol>
					{#each messages as message, index (message.id)}
						{@const mine = message.player === null}
						{#if otherDay(index)}
							<li class="py-3 text-center text-xs font-medium text-muted-foreground">
								{day(message.at)}
							</li>
						{/if}
						<li class="flex flex-col {mine ? 'items-end' : 'items-start'}">
							{#if apart(index) || otherDay(index)}
								<p class="mt-3 mb-1 flex max-w-full items-baseline gap-2 px-1 text-xs">
									<span class="truncate font-semibold">
										{message.player ?? message.user ?? t('chat.server')}
									</span>
									{#if message.character && message.character !== message.player}
										<span class="truncate text-muted-foreground">{message.character}</span>
									{/if}
									<time class="shrink-0 text-muted-foreground" title={date(message.at)}>
										{time(message.at)}
									</time>
								</p>
							{/if}
							<p
								class="mb-1 max-w-[85%] rounded-2xl px-3.5 py-2 text-sm break-words whitespace-pre-wrap sm:max-w-[70%] {mine
									? 'rounded-br-md bg-teal-600 text-white dark:bg-teal-700'
									: 'rounded-bl-md bg-muted'}"
								title={date(message.at)}
							>
								{message.text}
							</p>
						</li>
					{/each}
				</ol>
			{/if}
		</div>
		{#if !follow}
			<Button
				size="sm"
				variant="secondary"
				class="absolute bottom-3 left-1/2 -translate-x-1/2 shadow-lg"
				onclick={() => box?.scrollTo({ top: box.scrollHeight })}
			>
				<ArrowDownToLine />{t('chat.latest')}
			</Button>
		{/if}
	</div>

	{#if can('console.command', server.id)}
		<form class="border-t p-3" onsubmit={say}>
			<div class="flex gap-2">
				<Input
					bind:ref={field}
					bind:value={text}
					maxlength={300}
					disabled={!ready || sending}
					placeholder={ready ? t('chat.write') : t('chat.stopped')}
					aria-label={t('chat.write')}
					autocomplete="off"
				/>
				<Button type="submit" disabled={!ready || sending || !text.trim()}>
					<Send /><span class="hidden sm:inline">{t('chat.send')}</span>
				</Button>
			</div>
			<p class="mt-2 text-xs text-muted-foreground">{t('players.message_help')}</p>
		</form>
	{/if}
</Card.Root>
