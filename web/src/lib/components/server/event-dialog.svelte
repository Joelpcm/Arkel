<script lang="ts">
	import { api } from '$lib/api/client';
	import type { Effect, GameEvent, NewGameEvent, Server } from '$lib/api/types';
	import DatePick from '$lib/components/date-pick.svelte';
	import Field from '$lib/components/field.svelte';
	import Pick from '$lib/components/pick.svelte';
	import TimePick from '$lib/components/time-pick.svelte';
	import { Button } from '$lib/components/ui/button';
	import * as Dialog from '$lib/components/ui/dialog';
	import { Input } from '$lib/components/ui/input';
	import { Label } from '$lib/components/ui/label';
	import WarnField from '$lib/components/warn-field.svelte';
	import { language, t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';
	import { dayName, DAYS, fromMoment, toMoment, type Moment } from '$lib/schedule';

	let {
		server,
		event,
		onclose
	}: { server: Server; event: GameEvent | null; onclose: (saved: boolean) => void } = $props();

	const EFFECTS: Effect[] = ['xp', 'harvest', 'taming', 'breeding'];
	const TIMES = [1.5, 2, 3, 4, 5, 10];

	// The dialog opens again for each event.
	/* svelte-ignore state_referenced_locally */
	const old = event;
	const weekly = old?.when.kind === 'weekly' ? old.when : null;
	const once = old?.when.kind === 'once' ? old.when : null;

	let name = $state(old?.name ?? t('events.weekend'));
	let effects = $state<Record<Effect, number>>({
		xp: old ? 1 : 2,
		harvest: old ? 1 : 2,
		taming: old ? 1 : 2,
		breeding: 1,
		...old?.effects
	});
	let minutes = $state(old?.minutes ?? 15);
	let kind = $state<'weekly' | 'once'>(old?.when.kind ?? 'weekly');
	const moment = (day: number, at: number) => ({ day, hour: Math.floor(at / 60), minute: at % 60 });
	let from = $state(moment(weekly?.start_day ?? 5, weekly?.start ?? 18 * 60));
	let to = $state(moment(weekly?.end_day ?? 1, weekly?.end ?? 6 * 60));
	const timezone = weekly?.timezone ?? Intl.DateTimeFormat().resolvedOptions().timeZone;
	/** The next whole hour, tomorrow. */
	const tomorrow = Math.ceil(Date.now() / 3_600_000) * 3600 + 86400;
	let start = $state(toMoment(once?.start ?? tomorrow));
	let end = $state(toMoment(once?.end ?? tomorrow + 86400));

	let better = $derived(
		Object.fromEntries(Object.entries(effects).filter(([, times]) => times > 1))
	);
	let backwards = $derived(kind === 'once' && fromMoment(end) <= fromMoment(start));

	async function save(submit: SubmitEvent) {
		submit.preventDefault();
		const body: NewGameEvent = {
			name,
			effects: better,
			minutes,
			enabled: old?.enabled ?? true,
			when:
				kind === 'once'
					? { kind, start: fromMoment(start), end: fromMoment(end) }
					: {
							kind,
							start_day: from.day,
							start: from.hour * 60 + from.minute,
							end_day: to.day,
							end: to.hour * 60 + to.minute,
							timezone
						}
		};
		const path = `/servers/${server.id}/events`;
		const done = await attempt(
			() => (old ? api.put(`${path}/${old.id}`, body) : api.post(path, body)),
			t('common.saved')
		);
		if (done) onclose(true);
	}
</script>

{#snippet weekday(id: string, label: string, at: { day: number; hour: number; minute: number })}
	<div class="space-y-2">
		<Label for={id}>{label}</Label>
		<div class="flex flex-wrap items-center gap-2">
			<Pick
				{id}
				class="w-36"
				bind:value={() => String(at.day), (value) => (at.day = Number(value))}
				options={DAYS.map((day) => ({
					value: String(day),
					label: dayName(day, language.current)
				}))}
			/>
			<TimePick bind:hour={at.hour} bind:minute={at.minute} />
		</div>
	</div>
{/snippet}

{#snippet exact(id: string, label: string, at: Moment)}
	<div class="space-y-2">
		<Label for={id}>{label}</Label>
		<div class="flex flex-wrap items-center gap-2">
			<DatePick {id} {label} class="w-48" bind:value={at.date} />
			<TimePick bind:hour={at.hour} bind:minute={at.minute} />
		</div>
	</div>
{/snippet}

<Dialog.Root open onOpenChange={(open) => !open && onclose(false)}>
	<Dialog.Content class="max-h-[90dvh] overflow-y-auto">
		<form class="space-y-5" onsubmit={save}>
			<Dialog.Header>
				<Dialog.Title>{old ? t('events.edit') : t('events.new')}</Dialog.Title>
				<Dialog.Description>{t('events.dialog_text')}</Dialog.Description>
			</Dialog.Header>
			<Field id="event-name" label={t('events.name')} help={t('events.name_help')}>
				<Input id="event-name" bind:value={name} maxlength={60} required />
			</Field>
			<div class="space-y-2">
				<div class="grid grid-cols-2 gap-4">
					{#each EFFECTS as effect (effect)}
						<Field id="effect-{effect}" label={t(`events.effect.${effect}`)}>
							<Pick
								id="effect-{effect}"
								bind:value={
									() => String(effects[effect]), (value) => (effects[effect] = Number(value))
								}
								options={[...new Set([1, ...TIMES, effects[effect]])]
									.sort((a, b) => a - b)
									.map((times) => ({
										value: String(times),
										label: times === 1 ? t('events.same') : `×${times}`
									}))}
							/>
						</Field>
					{/each}
				</div>
				<p class="text-xs text-muted-foreground">{t('events.effects_help')}</p>
			</div>
			<Field id="event-when" label={t('tasks.when')}>
				<Pick
					id="event-when"
					bind:value={() => kind, (value) => (kind = value as typeof kind)}
					options={(['weekly', 'once'] as const).map((value) => ({
						value,
						label: t(`events.${value}`)
					}))}
				/>
			</Field>
			{#if kind === 'weekly'}
				{@render weekday('event-from', t('events.from'), from)}
				{@render weekday('event-to', t('events.to'), to)}
				<p class="text-xs text-muted-foreground">
					{t('tasks.timezone', { zone: timezone.replace('_', ' ') })}
				</p>
			{:else}
				{@render exact('event-start', t('events.from'), start)}
				{@render exact('event-end', t('events.to'), end)}
				{#if backwards}
					<p class="text-xs text-red-600 dark:text-red-400" role="alert">{t('error.bad_dates')}</p>
				{/if}
			{/if}
			<WarnField bind:minutes id="event-warn" />
			<Dialog.Footer>
				<Button type="button" variant="outline" onclick={() => onclose(false)}>
					{t('common.cancel')}
				</Button>
				<Button type="submit" disabled={backwards || Object.keys(better).length === 0}>
					{t('common.save')}
				</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
