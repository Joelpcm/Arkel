<!-- How browsers reach the panel, and what removes their warning. -->
<script lang="ts">
	import { Download, Globe, ShieldAlert, ShieldCheck } from '@lucide/svelte';
	import { onMount } from 'svelte';
	import { api } from '$lib/api/client';
	import type { Connection } from '$lib/api/types';
	import CopyButton from '$lib/components/copy-button.svelte';
	import Pick from '$lib/components/pick.svelte';
	import Section from '$lib/components/section.svelte';
	import { buttonVariants } from '$lib/components/ui/button';
	import { DEVICES, type Device, thisDevice } from '$lib/devices';
	import { t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';

	const safe = location.protocol === 'https:';
	let connection = $state.raw<Connection | null>(null);
	let device = $state<Device>(thisDevice(navigator.userAgent));
	let says = $derived(
		!connection
			? undefined
			: connection.proxied
				? t(safe ? 'secure.proxied' : 'secure.proxied_open')
				: t(`secure.${connection.mode}`)
	);
	onMount(() => void attempt(async () => void (connection = await api.get<Connection>('/tls'))));
</script>

<Section
	icon={safe ? ShieldCheck : ShieldAlert}
	title={t(safe ? 'secure.on' : 'secure.not')}
	text={says}
>
	{#if connection?.problem}
		<p class="text-sm text-red-600 dark:text-red-400" role="alert">{t('secure.problem')}</p>
	{/if}
</Section>

{#if connection && connection.mode !== 'off' && !connection.proxied}
	{#if connection.mode === 'made'}
		<Section icon={Download} title={t('secure.warning')} text={t('secure.warning_text')}>
			{#snippet actions()}
				<a class={buttonVariants({ size: 'sm' })} href="/ca.crt" download="arkel-ca.crt">
					{t('secure.download')}
				</a>
			{/snippet}
			<div class="space-y-4 text-sm">
				<Pick
					bind:value={() => device, (value) => (device = value as Device)}
					options={DEVICES.map((value) => ({ value, label: t(`secure.device.${value}`) }))}
					label={t('secure.device')}
					class="w-full sm:w-72"
				/>
				<ol class="list-decimal space-y-1.5 pl-5">
					{#each t(`secure.steps.${device}`).split('\n') as step (step)}<li>{step}</li>{/each}
				</ol>
				<div class="border-t pt-3">
					<p class="text-muted-foreground">{t('secure.fingerprint')}</p>
					<div class="flex items-center gap-2">
						<code class="min-w-0 text-xs break-all">{connection.fingerprint}</code>
						<CopyButton text={connection.fingerprint} />
					</div>
				</div>
			</div>
		</Section>
	{/if}
	<Section icon={Globe} title={t('secure.domain')} text={t('secure.domain_text')} />
{/if}
