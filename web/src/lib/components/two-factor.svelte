<script lang="ts">
	import { ShieldCheck } from '@lucide/svelte';
	import { onMount } from 'svelte';
	import { api } from '$lib/api/client';
	import type { TwoFactorStart } from '$lib/api/types';
	import CopyButton from '$lib/components/copy-button.svelte';
	import Field from '$lib/components/field.svelte';
	import Section from '$lib/components/section.svelte';
	import { Button } from '$lib/components/ui/button';
	import * as Dialog from '$lib/components/ui/dialog';
	import { Input } from '$lib/components/ui/input';
	import { t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';

	let { onchange }: { onchange: () => void } = $props();

	let status = $state<{ active: boolean; recovery_left: number } | null>(null);
	let open = $state(false);
	let password = $state('');
	let code = $state('');
	let start = $state<TwoFactorStart | null>(null);
	let recovery = $state<string[] | null>(null);
	let busy = $state(false);

	const load = () =>
		attempt(
			async () =>
				(status = await api.get<{ active: boolean; recovery_left: number }>('/auth/two-factor'))
		);
	onMount(() => void load());

	function begin() {
		password = code = '';
		start = recovery = null;
		open = true;
	}

	async function next(event: SubmitEvent) {
		event.preventDefault();
		busy = true;
		if (status?.active) {
			if (await attempt(() => api.post('/auth/two-factor/stop', { password }), t('two_factor.off')))
				open = false;
		} else if (!start) {
			await attempt(
				async () => (start = await api.post<TwoFactorStart>('/auth/two-factor', { password }))
			);
		} else {
			await attempt(
				async () => (recovery = await api.post<string[]>('/auth/two-factor/confirm', { code }))
			);
			onchange();
		}
		busy = false;
		// While the recovery codes are on screen the title must not change.
		if (!recovery) await load();
	}

	function close() {
		open = false;
		start = recovery = null;
		void load();
	}
</script>

<Section icon={ShieldCheck} title={t('two_factor.title')} text={t('two_factor.text')}>
	{#if status}
		<div class="flex flex-wrap items-center gap-x-4 gap-y-2">
			<p class="min-w-0 flex-1 basis-52 text-sm">
				{status.active
					? t('two_factor.is_on', { count: status.recovery_left })
					: t('two_factor.is_off')}
			</p>
			<Button variant={status.active ? 'outline' : 'default'} onclick={begin}>
				{status.active ? t('two_factor.turn_off') : t('two_factor.turn_on')}
			</Button>
		</div>
	{/if}
</Section>

<Dialog.Root bind:open={() => open, (value) => !value && close()}>
	<Dialog.Content
		class="max-h-[90dvh] overflow-y-auto"
		onInteractOutside={(event) => recovery && event.preventDefault()}
	>
		{#if recovery}
			<Dialog.Header>
				<Dialog.Title>{t('two_factor.recovery')}</Dialog.Title>
				<Dialog.Description>{t('two_factor.recovery_text')}</Dialog.Description>
			</Dialog.Header>
			<div class="flex items-start gap-2 rounded-lg border p-3">
				<ul class="grid flex-1 gap-x-6 gap-y-1 font-mono text-sm sm:grid-cols-2">
					{#each recovery as one (one)}<li>{one}</li>{/each}
				</ul>
				<CopyButton text={recovery.join('\n')} />
			</div>
			<Dialog.Footer><Button onclick={close}>{t('two_factor.saved')}</Button></Dialog.Footer>
		{:else}
			<form class="space-y-5" onsubmit={next}>
				<Dialog.Header>
					<Dialog.Title>{t('two_factor.title')}</Dialog.Title>
					<Dialog.Description>
						{start ? t('two_factor.scan') : t('two_factor.password_text')}
					</Dialog.Description>
				</Dialog.Header>
				{#if start}
					<!-- Always dark on white, with its margin: cameras need it. -->
					<svg
						viewBox="-4 -4 {start.size + 8} {start.size + 8}"
						class="mx-auto w-56 rounded-lg bg-white"
						shape-rendering="crispEdges"
						role="img"
						aria-label={t('two_factor.qr')}
					>
						<path d={start.path} fill="#000" />
					</svg>
					<div>
						<p class="text-sm text-muted-foreground">{t('two_factor.by_hand')}</p>
						<p class="flex items-center gap-1 font-mono text-sm break-all">
							{start.secret.match(/.{1,4}/g)?.join(' ')}
							<CopyButton text={start.secret} />
						</p>
					</div>
					<Field id="two-code" label={t('login.code')}>
						<Input
							id="two-code"
							bind:value={code}
							required
							inputmode="numeric"
							autocomplete="one-time-code"
							maxlength={10}
							class="font-mono"
						/>
					</Field>
				{:else}
					<Field id="two-password" label={t('account.current')}>
						<Input
							id="two-password"
							type="password"
							bind:value={password}
							required
							autocomplete="current-password"
						/>
					</Field>
				{/if}
				<Dialog.Footer>
					<Button type="button" variant="outline" onclick={close}>{t('common.cancel')}</Button>
					<Button type="submit" disabled={busy}>
						{status?.active
							? t('two_factor.turn_off')
							: start
								? t('two_factor.turn_on')
								: t('common.next')}
					</Button>
				</Dialog.Footer>
			</form>
		{/if}
	</Dialog.Content>
</Dialog.Root>
