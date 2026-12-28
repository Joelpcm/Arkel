<!-- What the maps share: the memory, the disk and the cores of the machine. -->
<script lang="ts">
	import { HardDrive, MemoryStick, Microchip } from '@lucide/svelte';
	import type { Component } from 'svelte';
	import { can } from '$lib/auth.svelte';
	import { bytes } from '$lib/format';
	import { t } from '$lib/i18n';
	import { live } from '$lib/live.svelte';
	import Cores from './cores.svelte';
	import Section from './section.svelte';

	let game = $derived(live.game);
	let used = $derived(game?.memory_total ? 100 * (1 - game.memory_free / game.memory_total) : 0);
</script>

{#snippet row(Icon: Component, label: string, value: string, tone: string, href?: string)}
	<p class="flex items-baseline gap-2 text-sm">
		<Icon class="h-4 w-4 shrink-0 self-center text-muted-foreground" />
		{#if href}<a class="hover:underline" {href}>{label}</a>{:else}<span>{label}</span>{/if}
		<span class="ml-auto font-semibold tabular-nums {tone}">{value}</span>
	</p>
{/snippet}

{#if game}
	<Section icon={Microchip} title={t('dashboard.machine')}>
		<div class="space-y-4">
			<div class="space-y-2">
				{@render row(
					MemoryStick,
					t('server.memory'),
					t('dashboard.memory_detail', {
						free: bytes(game.memory_free),
						total: bytes(game.memory_total)
					}),
					used > 90 ? 'text-danger' : used > 75 ? 'text-warn' : ''
				)}
				<div class="h-1.5 overflow-hidden rounded-full bg-muted">
					<div
						class="h-full rounded-full transition-all duration-700 {used > 90
							? 'bg-danger'
							: used > 75
								? 'bg-warn'
								: 'bg-primary'}"
						style="width: {used}%"
					></div>
				</div>
			</div>
			{@render row(
				HardDrive,
				t('dashboard.disk'),
				bytes(game.disk_free),
				{ fine: '', low: 'text-warn', critical: 'text-danger' }[game.disk],
				can('settings.manage') ? '/settings?view=disk' : undefined
			)}
			<Cores />
		</div>
	</Section>
{/if}
