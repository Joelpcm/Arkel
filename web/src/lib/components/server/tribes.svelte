<script lang="ts">
	import { Hammer, HeartPulse, ScrollText, Search, Skull, Swords, Users } from '@lucide/svelte';
	import { api } from '$lib/api/client';
	import type { Server, TribeEntry, TribeKind, TribeLog } from '$lib/api/types';
	import { clock } from '$lib/clock.svelte';
	import Empty from '$lib/components/empty.svelte';
	import Pick from '$lib/components/pick.svelte';
	import Section from '$lib/components/section.svelte';
	import { Badge } from '$lib/components/ui/badge';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import { ago, date } from '$lib/format';
	import { language, t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';
	import { translate } from '$lib/tribes';

	let { server }: { server: Server } = $props();

	const KINDS = {
		tame: { icon: HeartPulse, color: 'bg-green-500/15 text-green-700 dark:text-green-400' },
		death: { icon: Skull, color: 'bg-red-500/15 text-red-700 dark:text-red-400' },
		kill: { icon: Swords, color: 'bg-violet-500/15 text-violet-700 dark:text-violet-400' },
		destroyed: { icon: Hammer, color: 'bg-amber-500/15 text-amber-700 dark:text-amber-400' },
		member: { icon: Users, color: 'bg-sky-500/15 text-sky-700 dark:text-sky-400' },
		other: { icon: ScrollText, color: 'bg-muted text-muted-foreground' }
	};
	const NAMES = Object.keys(KINDS) as TribeKind[];

	let tribe = $state('');
	let kind = $state<TribeKind | ''>('');
	let words = $state('');
	let wanted = $state('');
	let log = $state<TribeLog | null>(null);
	let older = $state<TribeEntry[]>([]);
	let more = $state(false);
	let busy = $state(false);
	let filtered = $derived(Boolean(tribe || kind || wanted));
	let entries = $derived.by(() => {
		const latest = log?.entries ?? [];
		const seen = new Set(latest.map((entry) => entry.id));
		return [...latest, ...older.filter((entry) => !seen.has(entry.id))];
	});

	function path(before?: number): string {
		const all = { tribe, kind, q: wanted, before: before ? String(before) : '' };
		const some = Object.entries(all).filter(([, value]) => value);
		return `/servers/${server.id}/tribe-log?${new URLSearchParams(some)}`;
	}

	let asked = 0;
	async function load(fresh: boolean) {
		const turn = ++asked;
		await attempt(async () => {
			const answer = await api.get<TribeLog>(path());
			if (turn !== asked) return;
			if (fresh) {
				older = [];
				more = answer.more;
			} else {
				// What no longer fits in the first page stays in sight.
				older = entries;
			}
			log = answer;
		});
	}
	async function loadMore() {
		const [last, turn] = [entries.at(-1), asked];
		if (!last) return;
		busy = true;
		await attempt(async () => {
			const answer = await api.get<TribeLog>(path(last.id));
			if (turn !== asked) return;
			older = [...older, ...answer.entries];
			more = answer.more;
		});
		busy = false;
	}

	$effect(() => {
		void [tribe, kind, wanted];
		void load(true);
		const timer = setInterval(() => !busy && void load(false), 10_000);
		return () => clearInterval(timer);
	});
	$effect(() => {
		const next = words.trim();
		const timer = setTimeout(() => (wanted = next), 300);
		return () => clearTimeout(timer);
	});
</script>

{#if log}
	<Section icon={ScrollText} title={t('tribes.title')} text={t('tribes.text')}>
		{#if log.tribes.length === 0}
			<Empty icon={ScrollText} title={t('tribes.none')} text={t('tribes.none_text')} />
		{:else}
			<div class="space-y-4">
				<div class="flex flex-wrap gap-2">
					<Pick
						class="w-full sm:w-56"
						label={t('tribes.tribe')}
						bind:value={tribe}
						options={[
							{ value: '', label: t('tribes.all') },
							...log.tribes.map(({ id, name, entries }) => ({
								value: id,
								label: `${name} (${entries})`
							}))
						]}
					/>
					<Pick
						class="w-full sm:w-52"
						label={t('tribes.kind')}
						bind:value={() => kind, (value) => (kind = value as typeof kind)}
						options={[
							{ value: '', label: t('tribes.any') },
							...NAMES.map((name) => ({ value: name, label: t(`tribes.kind.${name}`) }))
						]}
					/>
					<div class="relative w-full sm:ml-auto sm:w-64">
						<Search class="absolute top-2.5 left-3 h-4 w-4 text-muted-foreground" />
						<Input
							class="pl-9"
							bind:value={words}
							maxlength={100}
							placeholder={t('tribes.search')}
							aria-label={t('tribes.search')}
						/>
					</div>
				</div>
				<ul class="divide-y">
					{#each entries as entry (entry.id)}
						{@const { icon: Icon, color } = KINDS[entry.kind] ?? KINDS.other}
						<li class="flex gap-3 py-3">
							<span
								class="flex h-8 w-8 shrink-0 items-center justify-center rounded-full {color}"
								title={t(`tribes.kind.${entry.kind}`)}
							>
								<Icon class="h-4 w-4" />
								<span class="sr-only">{t(`tribes.kind.${entry.kind}`)}</span>
							</span>
							<div class="min-w-0 flex-1 space-y-1">
								<p class="text-sm break-words" title={entry.text}>
									{translate(entry.text, language.current)}
								</p>
								<p class="flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
									<Badge variant="secondary">{entry.tribe}</Badge>
									<span title={date(entry.at)}>{ago(entry.at, clock.now)}</span>
									· {t('tribes.day', { day: entry.day, time: entry.clock.slice(0, 5) })}
								</p>
							</div>
						</li>
					{:else}
						<li class="py-8 text-center text-sm text-muted-foreground">
							{filtered ? t('tribes.nothing') : t('tribes.none')}
						</li>
					{/each}
				</ul>
				{#if more}
					<div class="flex justify-center">
						<Button variant="outline" size="sm" disabled={busy} onclick={loadMore}>
							{t('audit.more')}
						</Button>
					</div>
				{/if}
			</div>
		{/if}
	</Section>
{/if}
