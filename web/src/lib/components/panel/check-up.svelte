<!-- Whether everything Arkel needs is fine, and a file to ask for help. -->
<script lang="ts">
	import {
		CircleCheck,
		CircleX,
		Info,
		LifeBuoy,
		LoaderCircle,
		RefreshCw,
		Stethoscope,
		TriangleAlert
	} from '@lucide/svelte';
	import { onMount } from 'svelte';
	import { api } from '$lib/api/client';
	import type { Check } from '$lib/api/types';
	import { byWorst, connection, words } from '$lib/checks';
	import Section from '$lib/components/section.svelte';
	import { Button, buttonVariants } from '$lib/components/ui/button';
	import { t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';

	const LOOK = {
		bad: { icon: CircleX, color: 'text-red-600 dark:text-red-400' },
		warn: { icon: TriangleAlert, color: 'text-amber-600 dark:text-amber-400' },
		tip: { icon: Info, color: 'text-sky-600 dark:text-sky-400' },
		ok: { icon: CircleCheck, color: 'text-green-600 dark:text-green-500' }
	};

	let checks = $state.raw<Check[] | null>(null);
	let busy = $state(false);
	let wrong = $derived(
		(checks ?? []).filter(({ outcome }) => outcome === 'bad' || outcome === 'warn').length
	);

	async function look() {
		busy = true;
		await attempt(async () => {
			const found = await api.get<Check[]>('/diagnosis');
			checks = byWorst([...found, ...connection(location.protocol, location.hostname)]);
		});
		busy = false;
	}
	onMount(() => void look());
</script>

<Section
	icon={Stethoscope}
	title={t('check.title')}
	text={!checks ? t('check.looking') : wrong ? t('check.wrong', { count: wrong }) : t('check.fine')}
>
	{#snippet actions()}
		<Button variant="outline" size="sm" disabled={busy} onclick={look}>
			{#if busy}<LoaderCircle class="animate-spin" />{:else}<RefreshCw />{/if}
			{t('check.again')}
		</Button>
	{/snippet}
	{#if checks}
		<ul class={['divide-y', busy && 'opacity-60']} aria-busy={busy}>
			{#each checks as check, index (index)}
				{@const { icon: Icon, color } = LOOK[check.outcome]}
				{@const { text, fix } = words(check)}
				<li class="flex gap-3 py-3 first:pt-0 last:pb-0">
					<span class="mt-0.5 shrink-0 {color}">
						<Icon class="h-5 w-5" aria-hidden="true" />
						<span class="sr-only">{t(`check.outcome.${check.outcome}`)}</span>
					</span>
					<div class="min-w-0 space-y-1 text-sm">
						<p class="break-words">
							{text}
							{#if check.server}
								<a class="whitespace-nowrap underline" href="/servers/{check.server}">
									{t('check.open_map')}
								</a>
							{/if}
						</p>
						{#if fix}<p class="text-muted-foreground">{fix}</p>{/if}
					</div>
				</li>
			{/each}
		</ul>
	{:else}
		<LoaderCircle class="h-5 w-5 animate-spin text-muted-foreground" />
	{/if}
</Section>

<Section icon={LifeBuoy} title={t('support.title')} text={t('support.text')}>
	<div class="space-y-4 text-sm">
		<p class="text-muted-foreground">{t('support.warning')}</p>
		<a class={buttonVariants({ variant: 'outline', size: 'sm' })} href="/api/v1/support" download>
			{t('support.download')}
		</a>
	</div>
</Section>
