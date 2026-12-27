<script lang="ts">
	import { ArrowUpCircle, Download, RefreshCw, Wrench } from '@lucide/svelte';
	import { api } from '$lib/api/client';
	import type { Game } from '$lib/api/types';
	import { can } from '$lib/auth.svelte';
	import { clock } from '$lib/clock.svelte';
	import Section from '$lib/components/section.svelte';
	import { Button } from '$lib/components/ui/button';
	import WarnDialog from '$lib/components/warn-dialog.svelte';
	import { confirm } from '$lib/confirm.svelte';
	import { ago } from '$lib/format';
	import { t } from '$lib/i18n';
	import { attempt, live, running } from '$lib/live.svelte';

	let game = $derived(live.game);
	let newer = $derived(!!game?.latest && !!game.build && game.latest !== game.build);
	let busy = $derived(!!running(null));
	let up = $derived(live.servers.some((server) => server.phase !== 'stopped'));
	let checking = $state(false);
	let asking = $state(false);
	let verifying = $state(false);

	async function check() {
		checking = true;
		await attempt(async () => (live.game = await api.post<Game>('/game/check')));
		checking = false;
	}

	async function repair() {
		// With maps open the players are warned, as for an update.
		if (up) {
			verifying = true;
			return;
		}
		const yes = await confirm({
			title: t('game.repair'),
			text: t('game.repair_text'),
			action: t('game.repair')
		});
		if (yes) await attempt(() => api.post('/game/verify', { minutes: 0 }));
	}
</script>

<Section icon={Download} title={t('dashboard.game')}>
	<p class="font-medium">
		{game?.build ? t('dashboard.game_build', { build: game.build }) : t('dashboard.game_none')}
	</p>
	{#if !game?.installed}
		<p class="text-sm text-muted-foreground">{t('dashboard.game_auto')}</p>
	{:else}
		{#if newer}
			<p class="mt-1 flex items-center gap-2 text-sm text-amber-700 dark:text-amber-400">
				<ArrowUpCircle class="h-4 w-4 shrink-0" />{t('game.new_build', { build: game.latest! })}
			</p>
		{/if}
		<p class="text-sm text-muted-foreground">
			{[
				game.latest && !newer && t('game.current'),
				game.checked_at && t('game.checked', { ago: ago(game.checked_at, clock.now) }),
				game.verified_at && t('game.verified', { ago: ago(game.verified_at, clock.now) })
			]
				.filter(Boolean)
				.join(' · ')}
		</p>
		{#if can('game.update')}
			<div class="mt-3 flex flex-wrap gap-2">
				{#if newer}
					<Button size="sm" disabled={busy} onclick={() => (asking = true)}>
						<ArrowUpCircle />{t('game.update')}
					</Button>
				{:else}
					<Button variant="outline" size="sm" disabled={busy || checking} onclick={check}>
						<RefreshCw class={checking ? 'animate-spin' : ''} />{t('game.check')}
					</Button>
				{/if}
				<Button variant="ghost" size="sm" disabled={busy} onclick={repair}>
					<Wrench />{t('game.repair')}
				</Button>
			</div>
		{/if}
	{/if}
</Section>

{#if asking}
	<WarnDialog
		title={t('game.update_title')}
		text={t('game.update_text')}
		action={t('game.update')}
		onclose={() => (asking = false)}
		onaccept={(minutes) => attempt(() => api.post('/game/update', { minutes }))}
	/>
{/if}

{#if verifying}
	<WarnDialog
		title={t('game.repair')}
		text={t('game.repair_up')}
		action={t('game.repair')}
		onclose={() => (verifying = false)}
		onaccept={(minutes) => attempt(() => api.post('/game/verify', { minutes }))}
	/>
{/if}
