<script lang="ts">
	import { ArrowDown, ArrowUp, PawPrint, Save, Search, SearchX, Sprout } from '@lucide/svelte';
	import { api } from '$lib/api/client';
	import type { Census, Server, Species } from '$lib/api/types';
	import { can } from '$lib/auth.svelte';
	import { clock } from '$lib/clock.svelte';
	import { plain } from '$lib/classes';
	import Empty from '$lib/components/empty.svelte';
	import Section from '$lib/components/section.svelte';
	import { Badge } from '$lib/components/ui/badge';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import * as Table from '$lib/components/ui/table';
	import { confirm } from '$lib/confirm.svelte';
	import { ago, count, date, day } from '$lib/format';
	import { t } from '$lib/i18n';
	import { attempt, running } from '$lib/live.svelte';
	import SpeciesDialog from './species-dialog.svelte';

	let { server }: { server: Server } = $props();

	const PAGE = 40;
	type Column = 'name' | 'wild' | 'change' | 'tamed' | 'top';

	let census = $state<Census | null>(null);
	let loaded = $state(false);
	/** Why it could not be read. */
	let failed = $state('');
	let show = $state<'all' | 'tamed'>('all');
	let words = $state('');
	let sort = $state<{ by: Column; down: boolean }>({ by: 'wild', down: true });
	let shown = $state(PAGE);
	let chosen = $state<Species | null>(null);
	let busy = $derived(Boolean(running(server.id)));

	const change = (one: Species) => one.wild - (one.before ?? one.wild);
	const value = (one: Species, by: Column) => (by === 'change' ? change(one) : one[by]);
	let most = $derived(Math.max(1, ...(census?.species.map((one) => one.wild) ?? [])));
	let columns = $derived<{ id: Column; class: string }[]>([
		{ id: 'name', class: '' },
		{ id: 'wild', class: 'text-right' },
		...(census?.compared
			? [{ id: 'change' as const, class: 'hidden text-right sm:table-cell' }]
			: []),
		{ id: 'tamed', class: 'text-right' },
		{ id: 'top', class: 'hidden text-right sm:table-cell' }
	]);
	let rows = $derived.by(() => {
		const wanted = plain(words.trim());
		const { by, down } = sort;
		return (census?.species ?? [])
			.filter((one) => show === 'all' || one.tamed > 0)
			.filter((one) => plain(one.name).includes(wanted) || plain(one.class).includes(wanted))
			.sort((a, b) => {
				const [x, y] = [value(a, by), value(b, by)];
				const order = typeof x === 'string' ? x.localeCompare(String(y)) : x - Number(y);
				return (down ? -order : order) || a.name.localeCompare(b.name);
			});
	});

	async function load() {
		try {
			census = await api.get<Census | null>(`/servers/${server.id}/census`);
			failed = '';
		} catch (error) {
			[census, failed] = [null, (error as Error).message];
		}
		loaded = true;
	}
	$effect(() => {
		// Count again each time that the map saves.
		void server.saved_at;
		void load();
	});
	$effect(() => {
		void [words, show, sort];
		shown = PAGE;
	});

	function order(by: Column) {
		sort = { by, down: sort.by === by ? !sort.down : by !== 'name' };
	}
	async function renew() {
		const yes = await confirm({
			title: t('power.wipe_title'),
			text: t('power.wipe_text'),
			action: t('power.wipe')
		});
		if (yes) await attempt(() => api.post(`/servers/${server.id}/wipe-dinos`), t('power.wiped'));
	}
</script>

{#snippet actions()}
	{#if server.phase === 'running' && can('servers.power', server.id)}
		<Button
			variant="outline"
			disabled={busy}
			title={t('census.save_help')}
			onclick={() => attempt(() => api.post(`/servers/${server.id}/save`))}
		>
			<Save />{t('census.save')}
		</Button>
	{/if}
{/snippet}

{#if loaded && !census}
	<Section icon={PawPrint} title={t('census.title')} text={t('census.text')} {actions}>
		<Empty
			icon={failed ? SearchX : PawPrint}
			title={failed ? t('census.failed') : t('census.none')}
			text={failed || t('census.none_text')}
		/>
	</Section>
{:else if census}
	<div class="space-y-6">
		<Section icon={PawPrint} title={t('census.title')} text={t('census.text')} {actions}>
			<div class="space-y-5">
				<dl class="grid grid-cols-3 gap-3">
					{#each [['wild', census.wild], ['tamed', census.tamed], ['species', census.species.length]] as const as [name, value] (name)}
						<div class="rounded-xl bg-muted/50 p-3 sm:p-4">
							<dt class="text-xs text-muted-foreground">{t(`census.${name}`)}</dt>
							<dd class="mt-0.5 text-xl font-bold tabular-nums sm:text-2xl">{count(value)}</dd>
						</div>
					{/each}
				</dl>
				<p class="text-xs text-muted-foreground">
					<span title={date(census.saved_at)}>
						{t('census.saved', { ago: ago(census.saved_at, clock.now) })}
					</span>
					{#if census.compared}· {t('census.compared', { day: day(census.compared) })}{/if}
					{#if census.lost > 0}· {t('census.lost', { count: census.lost })}{/if}
				</p>

				{#if census.gone.length > 0}
					<div class="space-y-3 rounded-xl border border-amber-500/40 bg-amber-500/10 p-4">
						<div class="flex flex-wrap items-center gap-x-4 gap-y-2">
							<div class="min-w-0 flex-1 basis-64">
								<p class="text-sm font-medium">{t('census.gone')}</p>
								<p class="text-xs text-muted-foreground">{t('census.gone_text')}</p>
							</div>
							{#if server.phase === 'running' && can('console.command', server.id)}
								<Button variant="outline" size="sm" disabled={busy} onclick={renew}>
									<Sprout />{t('power.wipe')}
								</Button>
							{/if}
						</div>
						<ul class="flex flex-wrap gap-1.5">
							{#each census.gone as one (one.class)}
								<li>
									<Badge variant="secondary" title={one.class}>
										{t('census.gone_one', {
											name: one.name,
											count: count(one.count),
											day: day(one.seen_at)
										})}
									</Badge>
								</li>
							{/each}
						</ul>
					</div>
				{/if}

				<div class="flex flex-wrap items-center gap-2">
					<div class="flex gap-1.5" role="group" aria-label={t('census.title')}>
						{#each ['all', 'tamed'] as const as name (name)}
							<Button
								size="sm"
								variant={show === name ? 'default' : 'outline'}
								aria-pressed={show === name}
								onclick={() => (show = name)}
							>
								{t(`census.show_${name}`)}
							</Button>
						{/each}
					</div>
					<div class="relative w-full sm:ml-auto sm:w-64">
						<Search class="absolute top-2.5 left-3 h-4 w-4 text-muted-foreground" />
						<Input
							class="pl-9"
							bind:value={words}
							placeholder={t('census.search')}
							aria-label={t('census.search')}
						/>
					</div>
				</div>

				<Table.Root>
					<Table.Header>
						<Table.Row>
							{#each columns as column (column.id)}
								<Table.Head
									class={column.class}
									aria-sort={sort.by === column.id
										? sort.down
											? 'descending'
											: 'ascending'
										: undefined}
								>
									<button
										type="button"
										class="inline-flex items-center gap-1 rounded-sm hover:text-foreground"
										onclick={() => order(column.id)}
									>
										{t(`census.column.${column.id}`)}
										{#if sort.by === column.id}
											{#if sort.down}<ArrowDown class="h-3.5 w-3.5" />
											{:else}<ArrowUp class="h-3.5 w-3.5" />{/if}
										{/if}
									</button>
								</Table.Head>
							{/each}
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each rows.slice(0, shown) as one (one.class)}
							<Table.Row class="relative">
								<Table.Cell class="max-w-40 sm:max-w-none">
									<button
										type="button"
										class="block w-full truncate text-left font-medium after:absolute after:inset-0"
										title={one.class}
										onclick={() => (chosen = one)}
									>
										{one.name}
									</button>
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									<span class="flex items-center justify-end gap-3">
										<span
											class="hidden h-1.5 w-28 overflow-hidden rounded-full bg-muted md:block"
											aria-hidden="true"
										>
											<span
												class="block h-full rounded-full bg-teal-600"
												style="width: {(one.wild / most) * 100}%"
											></span>
										</span>
										<span class="w-12">{count(one.wild)}</span>
									</span>
								</Table.Cell>
								{#if census.compared}
									<Table.Cell
										class="hidden text-right text-muted-foreground tabular-nums sm:table-cell"
									>
										{change(one) === 0
											? '='
											: `${change(one) > 0 ? '+' : '−'}${count(Math.abs(change(one)))}`}
									</Table.Cell>
								{/if}
								<Table.Cell class="text-right tabular-nums">
									{#if one.tamed}{count(one.tamed)}{:else}<span class="text-muted-foreground">
											–
										</span>{/if}
								</Table.Cell>
								<Table.Cell class="hidden text-right tabular-nums sm:table-cell">
									{one.wild ? one.top : '–'}
								</Table.Cell>
							</Table.Row>
						{:else}
							<Table.Row>
								<Table.Cell colspan={columns.length} class="py-8 text-center text-muted-foreground">
									{show === 'tamed' && !words ? t('census.no_tamed') : t('census.nothing')}
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
				{#if rows.length > shown}
					<div class="flex justify-center">
						<Button variant="outline" size="sm" onclick={() => (shown = rows.length)}>
							{t('census.more', { count: rows.length - shown })}
						</Button>
					</div>
				{/if}
			</div>
		</Section>
	</div>
	<SpeciesDialog {server} bind:species={chosen} />
{/if}
