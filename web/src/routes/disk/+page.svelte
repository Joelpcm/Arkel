<script lang="ts">
	import { BellRing, ChartNoAxesColumn, HardDrive } from '@lucide/svelte';
	import { onMount } from 'svelte';
	import { api } from '$lib/api/client';
	import type { DiskUsage, PanelSettings } from '$lib/api/types';
	import Field from '$lib/components/field.svelte';
	import Page from '$lib/components/page.svelte';
	import PageHeader from '$lib/components/page-header.svelte';
	import Pick from '$lib/components/pick.svelte';
	import Section from '$lib/components/section.svelte';
	import { bytes, percent } from '$lib/format';
	import { t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';

	const GB = 1024 ** 3;
	const LIMITS = [5, 10, 20, 30, 50, 100];

	let usage = $state.raw<DiskUsage | null>(null);
	let warn = $state<number | null>(null);

	interface Row {
		name: string;
		href?: string;
		size: number;
		detail: string;
	}
	/** The biggest first, and at the end what the panel does not know. */
	let rows = $derived.by<Row[]>(() => {
		if (!usage) return [];
		const known: Row[] = usage.servers.map(({ server, name, world, mods, backups }) => ({
			name,
			href: `/servers/${server}?tab=backups`,
			size: world + mods + backups,
			detail: [
				t('disk.backups', { size: bytes(backups) }),
				t('disk.worlds', { size: bytes(world) }),
				...(mods ? [t('disk.mods', { size: bytes(mods) })] : [])
			].join(' · ')
		}));
		if (usage.game) known.push({ name: t('disk.game'), size: usage.game, detail: '' });
		return [
			...known.sort((a, b) => b.size - a.size),
			{ name: t('disk.other'), size: usage.other, detail: t('disk.other_help') }
		];
	});

	onMount(() => {
		void attempt(async () => (usage = await api.get<DiskUsage>('/disk')));
		void attempt(async () => (warn = (await api.get<PanelSettings>('/settings')).disk.warn_gb));
	});

	async function choose(value: string) {
		warn = Number(value);
		await attempt(() => api.put('/settings/disk', { warn_gb: warn }), t('common.saved'));
	}
</script>

<Page>
	<PageHeader
		icon={HardDrive}
		title={t('disk.title')}
		subtitle={usage
			? t('disk.text', { free: bytes(usage.free), total: bytes(usage.total) })
			: undefined}
	/>
	{#if usage}
		{@const total = usage.total}
		<div class="grid items-start gap-6 lg:grid-cols-3">
			<div class="lg:col-span-2">
				<Section icon={ChartNoAxesColumn} title={t('disk.what')}>
					<ul class="divide-y">
						{#each rows as row, index (index)}
							<li class="py-3 first:pt-0 last:pb-0">
								<div class="flex items-baseline gap-3">
									<p class="min-w-0 flex-1 truncate font-medium">
										{#if row.href}
											<a class="hover:underline" href={row.href}>{row.name}</a>
										{:else}
											{row.name}
										{/if}
									</p>
									<p class="font-medium tabular-nums">{bytes(row.size)}</p>
									<p class="w-14 text-right text-sm text-muted-foreground tabular-nums">
										{percent((100 * row.size) / total)}
									</p>
								</div>
								<div class="mt-2 h-1.5 overflow-hidden rounded-full bg-muted">
									<div
										class="h-full rounded-full {index === rows.length - 1
											? 'bg-gray-400 dark:bg-gray-500'
											: 'bg-teal-500'}"
										style="width: {(100 * row.size) / total}%"
									></div>
								</div>
								{#if row.detail}
									<p class="mt-1.5 text-xs text-muted-foreground">{row.detail}</p>
								{/if}
							</li>
						{/each}
					</ul>
				</Section>
			</div>
			<Section icon={BellRing} title={t('disk.notice')}>
				<div class="space-y-5">
					{#if warn !== null}
						<Field
							id="warn"
							label={t('disk.warn')}
							help={t('disk.warn_help', { size: bytes(20 * GB) })}
						>
							<Pick
								id="warn"
								bind:value={() => String(warn), (value) => void choose(value)}
								options={[...new Set([...LIMITS, warn])]
									.sort((a, b) => a - b)
									.map((gb) => ({ value: String(gb), label: bytes(gb * GB) }))}
							/>
						</Field>
					{/if}
					<p class="text-sm text-muted-foreground">{t('disk.tip')}</p>
				</div>
			</Section>
		</div>
	{/if}
</Page>
