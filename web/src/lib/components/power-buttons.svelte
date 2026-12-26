<script lang="ts">
	import {
		CopyPlus,
		EllipsisVertical,
		Play,
		RotateCw,
		Skull,
		Sprout,
		Square,
		Trash2
	} from '@lucide/svelte';
	import { goto } from '$app/navigation';
	import { api } from '$lib/api/client';
	import type { Server } from '$lib/api/types';
	import { can } from '$lib/auth.svelte';
	import { Button } from '$lib/components/ui/button';
	import CopyDialog from '$lib/components/server/copy-dialog.svelte';
	import WarnDialog from '$lib/components/warn-dialog.svelte';
	import * as Menu from '$lib/components/ui/dropdown-menu';
	import { confirm } from '$lib/confirm.svelte';
	import { t } from '$lib/i18n';
	import { attempt, running } from '$lib/live.svelte';

	let { server, compact = false }: { server: Server; compact?: boolean } = $props();

	let sending = $state(false);
	let busy = $derived(sending || !!running(server.id));
	let up = $derived(['running', 'starting', 'stopping'].includes(server.phase));
	let path = $derived(`/servers/${server.id}`);

	let asking = $state<'stop' | 'restart' | null>(null);

	async function send(action: 'start' | 'stop' | 'restart' | 'kill', minutes = 0) {
		sending = true;
		await attempt(() => api.post(`${path}/${action}`, { minutes }));
		sending = false;
	}

	/** Leaving players without a server deserves a question. */
	async function ask(action: 'stop' | 'restart') {
		if (server.players.length > 0) asking = action;
		else await send(action);
	}

	async function kill() {
		const yes = await confirm({
			title: t('power.kill_title', { name: server.name }),
			text: t('power.kill_text'),
			action: t('power.kill'),
			danger: true
		});
		if (yes) await send('kill');
	}

	async function wipe() {
		const yes = await confirm({
			title: t('power.wipe_title'),
			text: t('power.wipe_text'),
			action: t('power.wipe')
		});
		if (yes) await attempt(() => api.post(`${path}/wipe-dinos`), t('power.wiped'));
	}

	async function remove() {
		const yes = await confirm({
			title: t('power.delete_title', { name: server.name }),
			text: t('power.delete_text'),
			action: t('power.delete'),
			danger: true
		});
		if (!yes) return;
		if (await attempt(() => api.delete(path), t('power.deleted'))) await goto('/servers');
	}

	let size = $derived<'icon' | 'default'>(compact ? 'icon' : 'default');
	let powers = $derived(can('servers.power', server.id));
	let commands = $derived(can('console.command', server.id));
	let copying = $state(false);
	let copies = $derived(!compact && can('servers.create') && can('config.edit', server.id));
	let deletes = $derived(!compact && can('servers.delete', server.id));
</script>

<div class="flex items-center gap-2">
	{#if powers}
		{#if up}
			<Button
				variant="outline"
				{size}
				disabled={busy}
				onclick={() => ask('restart')}
				title={t('power.restart')}
				aria-label={t('power.restart')}
			>
				<RotateCw />{#if !compact}<span class="hidden sm:inline">{t('power.restart')}</span>{/if}
			</Button>
			<Button
				variant="destructive"
				{size}
				disabled={busy}
				onclick={() => ask('stop')}
				title={t('power.stop')}
				aria-label={t('power.stop')}
			>
				<Square />{#if !compact}{t('power.stop')}{/if}
			</Button>
		{:else}
			<Button
				class="bg-green-600 text-white hover:bg-green-700"
				{size}
				disabled={busy}
				onclick={() => send('start')}
				title={t('power.start')}
				aria-label={t('power.start')}
			>
				<Play />{#if !compact}{t('power.start')}{/if}
			</Button>
		{/if}
	{/if}
	{#if !compact && (powers || commands || copies || deletes)}
		<Menu.Root>
			<Menu.Trigger>
				{#snippet child({ props })}
					<Button variant="ghost" size="icon" {...props} aria-label={t('power.more')}>
						<EllipsisVertical />
					</Button>
				{/snippet}
			</Menu.Trigger>
			<Menu.Content align="end">
				{#if commands}
					<Menu.Item disabled={server.phase !== 'running'} onclick={wipe}>
						<Sprout />{t('power.wipe')}
					</Menu.Item>
				{/if}
				{#if copies}
					<Menu.Item onclick={() => (copying = true)}><CopyPlus />{t('copy.action')}</Menu.Item>
				{/if}
				{#if powers}
					<Menu.Item disabled={!up} onclick={kill}><Skull />{t('power.kill')}</Menu.Item>
				{/if}
				{#if deletes}
					<Menu.Item variant="destructive" disabled={up || busy} onclick={remove}>
						<Trash2 />{t('power.delete')}
					</Menu.Item>
				{/if}
			</Menu.Content>
		</Menu.Root>
	{/if}
</div>

{#if copying}<CopyDialog {server} onclose={() => (copying = false)} />{/if}
{#if asking}
	{@const action = asking}
	<WarnDialog
		title={t(`power.${action}_title`, { name: server.name })}
		text={t('power.players_online', { count: server.players.length })}
		action={t(`power.${action}`)}
		onclose={() => (asking = null)}
		onaccept={(minutes) => send(action, minutes)}
	/>
{/if}
