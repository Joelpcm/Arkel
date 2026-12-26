<!-- Who changed what in the settings, and going back. -->
<script lang="ts">
	import { ArrowRight, History, Undo2 } from '@lucide/svelte';
	import { onMount } from 'svelte';
	import { api } from '$lib/api/client';
	import type {
		Catalog,
		GameClasses,
		Server,
		SettingsChange,
		SettingsVersion
	} from '$lib/api/types';
	import { can } from '$lib/auth.svelte';
	import { clock } from '$lib/clock.svelte';
	import Section from '$lib/components/section.svelte';
	import { Button } from '$lib/components/ui/button';
	import { find, label } from '$lib/classes';
	import { confirm } from '$lib/confirm.svelte';
	import { ago, date } from '$lib/format';
	import { language, maybe, t } from '$lib/i18n';
	import { attempt, loadCatalog } from '$lib/live.svelte';
	import { listOf } from '$lib/rules';

	let { server }: { server: Server } = $props();

	const FEW = 6;
	let versions = $state<SettingsVersion[] | null>(null);
	let catalog = $state<Catalog | null>(null);
	let classes = $state.raw<GameClasses>({});
	let whole = $state<number[]>([]);
	let editable = $derived(can('config.edit', server.id));
	const base = $derived(`/servers/${server.id}`);

	async function load() {
		versions = await api.get<SettingsVersion[]>(`${base}/versions`);
	}
	onMount(() =>
		attempt(async () => {
			[catalog, classes] = await Promise.all([
				loadCatalog(),
				api.get<GameClasses>(`${base}/classes`),
				load()
			]);
		})
	);

	function title({ key }: SettingsChange): string {
		const list = listOf(key);
		if (list) return t(`config.${list}`);
		const setting = catalog?.settings.find(
			(other) => other.key.toLowerCase() === key.toLowerCase()
		);
		if (setting) return setting.label[language.current];
		// Such as `PerLevelStatsMultiplier_Player[7]`.
		const [, group, stat] = /^(.*)\[(\d+)\]$/.exec(key) ?? [];
		const column = group
			?.replace('PerLevelStatsMultiplier_', '')
			.replace('PlayerBaseStatMultipliers', 'Base');
		if (group === 'ItemStatClamps')
			return `${t('clamps.title')}: ${maybe(`clamp.${stat}`) ?? stat}`;
		const name = maybe(`stat.${stat}`);
		const of = maybe(`stats.${column}`);
		return name && of ? `${of}: ${name}` : key;
	}

	const all = $derived(Object.values(classes).flat());
	/** Creatures may be named by their family. */
	const named = (name: string) =>
		label(all.find((item) => item.class === name || item.tag === name) ?? find(all, name));

	const value = (text: string | undefined) => {
		if (text === undefined || text === '') return t('versions.normal');
		if (/^true$/i.test(text)) return t('common.on');
		if (/^false$/i.test(text)) return t('common.off');
		return text;
	};

	async function undo(version: SettingsVersion, later: number) {
		const yes = await confirm({
			title: t('versions.undo_title'),
			text:
				later > 1
					? t('versions.undo_later', { count: later })
					: t(later === 1 ? 'versions.undo_one' : 'versions.undo_text'),
			action: t('versions.undo')
		});
		if (!yes) return;
		await attempt(async () => {
			await api.post(`${base}/versions/${version.previous}/restore`);
			await load();
		}, t('versions.undone'));
	}
</script>

{#if versions}
	<Section icon={History} title={t('config.versions')} text={t('versions.text')}>
		<ol class="divide-y">
			{#each versions as version, index (version.id)}
				{@const open = whole.includes(version.id)}
				<li class="flex flex-col gap-3 py-4 first:pt-0 last:pb-0 sm:flex-row sm:items-start">
					<div class="min-w-0 flex-1 space-y-2">
						<p class="text-sm">
							<span class="font-medium">{version.author ?? t('versions.panel')}</span>
							<span class="text-muted-foreground" title={date(version.at)}>
								· {ago(version.at, clock.now)}
							</span>
						</p>
						<ul class="space-y-1 text-sm">
							{#each open ? version.changes : version.changes.slice(0, FEW) as change (change.key)}
								<li class="flex flex-wrap items-center gap-x-2 gap-y-0.5">
									<span class="text-muted-foreground">{title(change)}</span>
									{#if change.names}
										<span class="min-w-0 break-words">
											{#if change.names.length === 0}
												{t('versions.table')}
											{:else}
												{change.names
													.slice(0, open ? undefined : 4)
													.map(named)
													.join(', ')}
												{#if !open && change.names.length > 4}
													{t('versions.and_more', { count: change.names.length - 4 })}
												{/if}
											{/if}
										</span>
									{:else}
										<span class="max-w-60 truncate line-through opacity-60" title={change.before}>
											{value(change.before)}
										</span>
										<ArrowRight class="h-3.5 w-3.5 shrink-0 text-muted-foreground" />
										<span class="max-w-60 truncate font-medium" title={change.after}>
											{value(change.after)}
										</span>
									{/if}
								</li>
							{/each}
						</ul>
						{#if !open && (version.changes.length > FEW || version.changes.some(({ names }) => names && names.length > 4))}
							<Button variant="ghost" size="sm" onclick={() => whole.push(version.id)}>
								{t('versions.whole')}
							</Button>
						{/if}
					</div>
					{#if editable}
						<Button variant="outline" size="sm" onclick={() => undo(version, index)}>
							<Undo2 />{index === 0 ? t('versions.undo') : t('versions.before')}
						</Button>
					{/if}
				</li>
			{:else}
				<li class="py-8 text-center text-sm text-muted-foreground">{t('versions.none')}</li>
			{/each}
		</ol>
	</Section>
{/if}
