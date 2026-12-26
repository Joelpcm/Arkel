<script lang="ts">
	import { Ban, EllipsisVertical, Megaphone, UserX, Users } from '@lucide/svelte';
	import { api } from '$lib/api/client';
	import type { Player, Server } from '$lib/api/types';
	import { can } from '$lib/auth.svelte';
	import CopyButton from '$lib/components/copy-button.svelte';
	import Section from '$lib/components/section.svelte';
	import { Button } from '$lib/components/ui/button';
	import * as Menu from '$lib/components/ui/dropdown-menu';
	import { Input } from '$lib/components/ui/input';
	import { confirm } from '$lib/confirm.svelte';
	import { t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';
	import ListDialog from './list-dialog.svelte';

	let { server }: { server: Server } = $props();
	let message = $state('');
	let banning = $state<Player | null>(null);
	let commands = $derived(can('console.command', server.id));

	const run = (command: string, done: string) =>
		attempt(() => api.post(`/servers/${server.id}/command`, { command }), done);

	async function kick(player: Player) {
		const yes = await confirm({
			title: t('players.kick_title', { name: player.name }),
			text: t('players.kick_text'),
			action: t('players.kick'),
			danger: true
		});
		if (yes) await run(`KickPlayer ${player.id}`, t('players.done'));
	}

	async function announce(event: SubmitEvent) {
		event.preventDefault();
		const text = message.trim();
		const say = () => api.post(`/servers/${server.id}/chat`, { text });
		if (await attempt(say, t('players.announced'))) message = '';
	}
</script>

<Section icon={Users} title={t('server.online')}>
	<ul class="divide-y">
		{#each server.players as player (player.id)}
			<li class="flex items-center gap-3 py-2">
				<span class="h-2 w-2 shrink-0 rounded-full bg-green-500"></span>
				<span class="min-w-0 flex-1 truncate font-medium">{player.name}</span>
				<span class="hidden truncate font-mono text-xs text-muted-foreground xl:block">
					{player.id}
				</span>
				<CopyButton text={player.id} />
				{#if commands}
					<Menu.Root>
						<Menu.Trigger>
							{#snippet child({ props })}
								<Button
									variant="ghost"
									size="icon"
									class="h-8 w-8"
									{...props}
									aria-label="{t('power.more')}: {player.name}"
								>
									<EllipsisVertical />
								</Button>
							{/snippet}
						</Menu.Trigger>
						<Menu.Content align="end">
							<Menu.Item onclick={() => kick(player)}>
								<UserX />{t('players.kick')}
							</Menu.Item>
							<Menu.Item variant="destructive" onclick={() => (banning = player)}>
								<Ban />{t('players.banned_on')}
							</Menu.Item>
						</Menu.Content>
					</Menu.Root>
				{/if}
			</li>
		{:else}
			<li class="py-6 text-center text-sm text-muted-foreground">{t('server.nobody')}</li>
		{/each}
	</ul>
	{#if commands && server.phase === 'running'}
		<form class="mt-4 flex gap-2 border-t pt-4" onsubmit={announce}>
			<Input
				bind:value={message}
				maxlength={300}
				required
				placeholder={t('players.message')}
				aria-label={t('players.message')}
			/>
			<Button type="submit" variant="outline"><Megaphone />{t('players.announce')}</Button>
		</form>
		<p class="mt-2 text-xs text-muted-foreground">{t('players.message_help')}</p>
	{/if}
</Section>

{#if banning}
	<ListDialog
		{server}
		change={{ list: 'banned', on: true, player: banning }}
		onclose={() => (banning = null)}
	/>
{/if}
