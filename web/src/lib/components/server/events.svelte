<script lang="ts">
	import { PartyPopper, Pencil, Plus, Puzzle, Trash2 } from '@lucide/svelte';
	import { api } from '$lib/api/client';
	import type { Effect, GameEvent, NewGameEvent, Server } from '$lib/api/types';
	import { can } from '$lib/auth.svelte';
	import Section from '$lib/components/section.svelte';
	import { Badge } from '$lib/components/ui/badge';
	import { Button } from '$lib/components/ui/button';
	import { Switch } from '$lib/components/ui/switch';
	import { confirm } from '$lib/confirm.svelte';
	import { date } from '$lib/format';
	import { language, t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';
	import { modName } from '$lib/seasons';
	import { clockTime, dayName } from '$lib/schedule';
	import EventDialog from './event-dialog.svelte';

	let { server }: { server: Server } = $props();

	let list = $state<GameEvent[] | null>(null);
	let editing = $state<{ event: GameEvent | null } | null>(null);
	let path = $derived(`/servers/${server.id}/events`);
	let editable = $derived(
		['tasks.edit', 'config.edit', 'servers.power'].every((permission) => can(permission, server.id))
	);
	let active = $derived(server.events.join());

	async function load() {
		await attempt(async () => (list = await api.get<GameEvent[]>(path)));
	}
	$effect(() => {
		// They start and end by themselves.
		void active;
		void load();
	});

	function when({ when }: GameEvent): string {
		if (when.kind === 'once') {
			return t('events.on_once', { start: date(when.start), end: date(when.end) });
		}
		const moment = (day: number, minutes: number) =>
			`${dayName(day, language.current)} ${clockTime(Math.floor(minutes / 60), minutes % 60)}`;
		return t('events.on_weekly', {
			start: moment(when.start_day, when.start),
			end: moment(when.end_day, when.end)
		});
	}

	function status(event: GameEvent): string {
		if (!event.enabled) return t('events.off');
		if (event.next_at === null) return t('events.over');
		return t(event.active ? 'events.ends' : 'events.starts', { date: date(event.next_at) });
	}

	const effects = (event: GameEvent) => Object.entries(event.effects) as [Effect, number][];

	async function toggle(event: GameEvent, enabled: boolean) {
		const { name, effects, mods, keep, when, minutes } = event;
		const body: NewGameEvent = { name, effects, mods, keep, when, minutes, enabled };
		await attempt(() => api.put(`${path}/${event.id}`, body));
		await load();
	}

	async function remove(event: GameEvent) {
		const yes = await confirm({
			title: t('events.delete_title', { name: event.name }),
			text: t(
				event.ran && event.keep && event.mods.length > 0
					? 'events.delete_kept'
					: 'events.delete_text'
			),
			action: t('events.delete'),
			danger: true
		});
		if (yes && (await attempt(() => api.delete(`${path}/${event.id}`)))) await load();
	}
</script>

{#snippet add()}
	{#if editable}
		<Button variant="outline" onclick={() => (editing = { event: null })}>
			<Plus />{t('events.new')}
		</Button>
	{/if}
{/snippet}

{#if list}
	<Section icon={PartyPopper} title={t('events.title')} text={t('events.text')} actions={add}>
		{#if list.length === 0}
			<p class="text-sm text-muted-foreground">{t('events.none')}</p>
		{/if}
		<ul class="divide-y">
			{#each list as event (event.id)}
				<li class="flex flex-wrap items-center gap-x-4 gap-y-2 py-3 first:pt-0 last:pb-0">
					<Switch
						checked={event.enabled}
						disabled={!editable}
						onCheckedChange={(on) => toggle(event, on)}
						aria-label={t('events.enabled', { name: event.name })}
					/>
					<div class="min-w-0 flex-1 basis-60 space-y-1">
						<p class="flex flex-wrap items-center gap-2 font-medium">
							{event.name}
							{#each event.mods as mod, index (mod)}
								<Badge variant="outline"><Puzzle />{modName(mod, event.mod_names[index])}</Badge>
							{/each}
							{#each effects(event) as [effect, times] (effect)}
								<Badge variant="secondary">{t(`events.effect.${effect}`)} ×{times}</Badge>
							{/each}
						</p>
						<p class="text-sm text-muted-foreground">{when(event)}</p>
						<p
							class="text-xs {event.active
								? 'text-teal-600 dark:text-teal-400'
								: 'text-muted-foreground'}"
						>
							{status(event)}
						</p>
						{#if event.ran && event.keep && !event.active && event.mods.length > 0}
							<p class="text-xs text-muted-foreground">{t('events.kept')}</p>
						{/if}
					</div>
					{#if editable}
						<div class="ml-auto flex gap-1">
							<Button
								variant="ghost"
								size="icon"
								aria-label={t('events.edit')}
								title={t('events.edit')}
								onclick={() => (editing = { event })}
							>
								<Pencil />
							</Button>
							<Button
								variant="ghost"
								size="icon"
								disabled={event.active}
								aria-label={t('events.delete')}
								title={event.active ? t('error.event_active') : t('events.delete')}
								onclick={() => remove(event)}
							>
								<Trash2 />
							</Button>
						</div>
					{/if}
				</li>
			{/each}
		</ul>
	</Section>
{/if}

{#if editing}
	<EventDialog
		{server}
		event={editing.event}
		onclose={(saved) => {
			editing = null;
			if (saved) void load();
		}}
	/>
{/if}
