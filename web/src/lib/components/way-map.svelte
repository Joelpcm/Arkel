<script lang="ts">
	import {
		Box,
		CircleHelp,
		ExternalLink,
		Globe,
		Mountain,
		RefreshCw,
		Route,
		Router,
		User
	} from '@lucide/svelte';
	import { api } from '$lib/api/client';
	import type { Server } from '$lib/api/types';
	import { can } from '$lib/auth.svelte';
	import CopyButton from '$lib/components/copy-button.svelte';
	import Section from '$lib/components/section.svelte';
	import { Button } from '$lib/components/ui/button';
	import { clock } from '$lib/clock.svelte';
	import { ago } from '$lib/format';
	import { t } from '$lib/i18n';
	import { attempt, mapName, running } from '$lib/live.svelte';
	import { loadNetwork, network } from '$lib/network.svelte';
	import { steps, weakest, type Step, type StepName, type Tone } from '$lib/way';
	import { phaseName } from './status';

	let { server, title = t('way.title') }: { server: Server; title?: string } = $props();

	const ICONS = { player: User, internet: Globe, router: Router, machine: Box, map: Mountain };
	const COLORS: Record<Tone, { box: string; line: string; dot: string }> = {
		ok: { box: 'text-ok', line: 'border-ok', dot: 'bg-ok' },
		bad: { box: 'text-danger', line: 'border-danger border-dashed', dot: 'bg-danger' },
		wait: { box: 'text-warn', line: 'border-warn border-dashed', dot: 'bg-warn' },
		unknown: { box: 'text-muted-foreground', line: 'border-idle border-dashed', dot: 'bg-idle' }
	};

	let outside = $state(true);
	let picked = $state<StepName | null>(null);
	let checking = $state(false);

	// Starting a map checks its port.
	$effect(() => {
		void server.phase;
		void loadNetwork();
	});

	let now = $derived(network.now);
	let way = $derived(now?.ways.find((way) => way.server === server.id));
	let all = $derived(now ? steps(now, server.id, server.phase, outside) : []);
	let shown = $derived(all.find((step) => step.name === picked) ? picked! : weakest(all));
	let closed = $derived(['stopped', 'crashed'].includes(server.phase) && !running(server.id));
	let port = $derived(server.game_port);
	let router = $derived(way?.router ?? 'unknown');

	function detail(step: Step): string {
		if (step.name === 'player') return t(outside ? 'way.outside' : 'way.inside');
		if (step.name === 'internet') return now?.public ?? t('network.unknown_address');
		if (step.name === 'router')
			return router === 'none' ? '' : `${port} UDP: ${t(`way.router.${router}`)}`;
		if (step.name === 'machine') return now?.lan ?? '';
		return `${mapName(server.map)}: ${phaseName(server.phase)}`;
	}

	async function check() {
		checking = true;
		await attempt(() => api.post(`/servers/${server.id}/router`), t('way.router.checked'));
		await loadNetwork();
		checking = false;
	}
</script>

{#snippet from(where: string)}
	<div class="w-fit rounded-md border p-0.5 {where}" role="group" aria-label={t('way.from')}>
		{#each [true, false] as side (side)}
			<Button
				variant={outside === side ? 'secondary' : 'ghost'}
				size="sm"
				class="h-7"
				aria-pressed={outside === side}
				onclick={() => ((outside = side), (picked = null))}
			>
				{t(side ? 'way.outside' : 'way.inside')}
			</Button>
		{/each}
	</div>
{/snippet}

{#snippet actions()}{@render from('hidden sm:flex')}{/snippet}

<Section icon={Route} {title} {actions}>
	<!-- Beside a long name there is no room on a phone. -->
	{@render from('mb-4 flex sm:hidden')}
	{#if now}
		<ol class="flex flex-col md:flex-row">
			{#each all as step, index (step.name)}
				{@const Icon = ICONS[step.name]}
				{@const color = COLORS[step.tone]}
				{#if index > 0}
					<li
						aria-hidden="true"
						class="ml-7 h-4 border-l-2 md:mt-6 md:ml-0 md:h-0 md:min-w-3 md:flex-1 md:border-t-2 md:border-l-0 {color.line}"
					></li>
				{/if}
				<li class="min-w-0 md:w-28 lg:w-32">
					<button
						type="button"
						aria-pressed={shown === step.name}
						onclick={() => (picked = step.name)}
						class="flex w-full items-center gap-3 rounded-lg border border-transparent p-2 text-left hover:bg-accent/50 focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none md:flex-col md:gap-1.5 md:text-center {shown ===
						step.name
							? 'border-border bg-accent/60'
							: ''}"
					>
						<span class="relative shrink-0 rounded-md border bg-background p-2 {color.box}">
							<Icon class="h-5 w-5" />
							<span
								class="absolute -top-1 -right-1 h-2.5 w-2.5 rounded-full ring-2 ring-card {color.dot}"
							></span>
						</span>
						<span class="min-w-0 md:w-full">
							<span class="block text-sm font-medium">{t(`way.${step.name}`)}</span>
							<span class="block text-xs break-words text-muted-foreground">{detail(step)}</span>
							<span class="sr-only">{t(`way.tone.${step.tone}`)}</span>
						</span>
					</button>
				</li>
			{/each}
		</ol>

		<div class="mt-4 space-y-3 rounded-lg border bg-background/50 p-4 text-sm" aria-live="polite">
			{#if shown === 'player'}
				<p class="break-words">
					{outside
						? t('way.player.outside', { name: server.name })
						: t('way.player.inside', { address: `${now.lan ?? '…'}:${port}` })}
				</p>
			{:else if shown === 'internet'}
				<p>
					{now.public
						? t(router === 'none' ? 'way.internet.none' : 'way.internet.ok', {
								address: now.public
							})
						: t('way.internet.unknown')}
				</p>
			{:else if shown === 'router'}
				<p>
					{#if router === 'open'}
						{t('way.router.open_text', { port })}
					{:else if router === 'closed'}
						{t('way.router.closed_text', { port })}
					{:else}
						{t(way?.at ? 'way.router.silent_text' : 'way.router.unknown_text', { port })}
					{/if}
				</p>
				{#if router !== 'open' && now.lan}
					{@const rule = t('way.router.rule_text', { port, address: now.lan })}
					<div>
						<p class="font-medium">{t('way.router.rule')}</p>
						<p class="flex items-center gap-2">
							<span class="min-w-0 break-words">{rule}</span><CopyButton text={rule} />
						</p>
						<p class="text-xs text-muted-foreground">{t('way.router.help')}</p>
					</div>
				{/if}
				<div class="flex flex-wrap items-center gap-2">
					{#if can('servers.power', server.id)}
						<Button variant="outline" size="sm" disabled={!closed || checking} onclick={check}>
							<RefreshCw class={checking ? 'animate-spin' : ''} />{t('way.router.check')}
						</Button>
					{/if}
					{#if now.gateway && router !== 'open'}
						<Button
							variant="ghost"
							size="sm"
							href="http://{now.gateway}"
							target="_blank"
							rel="noreferrer"
						>
							<ExternalLink />{t('way.router.open_page')}
						</Button>
					{/if}
				</div>
				<p class="text-xs text-muted-foreground">
					{#if way?.at}{t('way.router.seen', { when: ago(way.at, clock.now) })}{/if}
					{#if !closed}{t('way.router.busy')}{/if}
				</p>
			{:else if shown === 'machine'}
				<p>
					{now.lan ? t('way.machine.ok', { address: now.lan }) : t('way.machine.unknown')}
				</p>
			{:else}
				<p>{t(`way.map.${server.phase}`, { port })}</p>
			{/if}
		</div>
	{:else}
		<p class="flex items-center gap-2 text-sm text-muted-foreground">
			<CircleHelp class="h-4 w-4" />{t('way.tone.unknown')}
		</p>
	{/if}
</Section>
