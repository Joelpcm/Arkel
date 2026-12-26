<script lang="ts">
	import { api } from '$lib/api/client';
	import type { Action, Server, Task } from '$lib/api/types';
	import { can } from '$lib/auth.svelte';
	import { COMMANDS } from '$lib/commands';
	import Field from '$lib/components/field.svelte';
	import Pick from '$lib/components/pick.svelte';
	import TimePick from '$lib/components/time-pick.svelte';
	import { Button } from '$lib/components/ui/button';
	import WarnField from '$lib/components/warn-field.svelte';
	import * as Dialog from '$lib/components/ui/dialog';
	import { Input } from '$lib/components/ui/input';
	import { Label } from '$lib/components/ui/label';
	import { language, t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';
	import {
		dayName,
		DAYS,
		EVERY,
		EVERY_MINUTES,
		fromCron,
		toCron,
		type Schedule
	} from '$lib/schedule';

	let {
		server,
		task,
		onclose
	}: { server: Server; task: Task | null; onclose: (saved: boolean) => void } = $props();

	const KINDS = (
		[
			['backup', 'backups.create'],
			['restart', 'servers.power'],
			['stop', 'servers.power'],
			['start', 'servers.power'],
			['message', 'console.command'],
			['wipe_dinos', 'console.command'],
			['command', 'console.command']
		] as const
	).filter(([, permission]) => can(permission, server.id));
	function blank(kind: string): Action {
		if (kind === 'stop' || kind === 'restart') return { kind, minutes: 10 };
		if (kind === 'message') return { kind, text: '' };
		if (kind === 'command') return { kind, command: '' };
		return { kind: kind as 'backup' | 'start' | 'wipe_dinos' };
	}
	// The dialog opens again for each task.
	// svelte-ignore state_referenced_locally
	let action = $state<Action>(task ? { ...task.action } : blank(KINDS[0]?.[0] ?? 'backup'));
	// svelte-ignore state_referenced_locally
	let schedule = $state<Schedule>(
		(task && fromCron(task.schedule)) ?? { kind: 'daily', every: 6, hour: 5, minute: 0, days: [1] }
	);
	// svelte-ignore state_referenced_locally
	const timezone = task?.timezone ?? Intl.DateTimeFormat().resolvedOptions().timeZone;

	/** Only what is quick to do is worth repeating every few minutes. */
	let quick = $derived(action.kind === 'message' || action.kind === 'command');
	let repeats = $derived<Schedule['kind'][]>([
		'daily',
		'weekly',
		'hourly',
		...(quick ? (['minutes'] as const) : [])
	]);

	function choose(kind: string) {
		action = blank(kind);
		if (schedule.kind === 'minutes' && !quick) schedule.kind = 'daily';
	}

	async function save(event: SubmitEvent) {
		event.preventDefault();
		const body = { action, schedule: toCron(schedule), timezone, enabled: task?.enabled ?? true };
		const path = `/servers/${server.id}/tasks`;
		const done = await attempt(
			() => (task ? api.put(`${path}/${task.id}`, body) : api.post(path, body)),
			t('common.saved')
		);
		if (done) onclose(true);
	}
</script>

<Dialog.Root open onOpenChange={(open) => !open && onclose(false)}>
	<Dialog.Content>
		<form class="space-y-5" onsubmit={save}>
			<Dialog.Header>
				<Dialog.Title>{task ? t('tasks.edit') : t('tasks.new')}</Dialog.Title>
				<Dialog.Description>{t('tasks.text')}</Dialog.Description>
			</Dialog.Header>
			<Field id="action" label={t('tasks.action')} help={t(`action.${action.kind}_help`)}>
				<Pick
					id="action"
					bind:value={() => action.kind, choose}
					options={KINDS.map(([kind]) => ({ value: kind, label: t(`action.${kind}`) }))}
				/>
			</Field>
			{#if action.kind === 'stop' || action.kind === 'restart'}
				<WarnField bind:minutes={action.minutes} />
			{:else if action.kind === 'message'}
				<Field id="text" label={t('tasks.text_label')}>
					<Input id="text" bind:value={action.text} maxlength={300} required />
				</Field>
			{:else if action.kind === 'command'}
				<Field id="command" label={t('tasks.command_label')}>
					<Input
						id="command"
						class="font-mono"
						bind:value={action.command}
						maxlength={300}
						required
						list="commands"
						autocomplete="off"
						spellcheck={false}
					/>
					<datalist id="commands">
						{#each COMMANDS as command (command.name)}<option value={command.name}></option>{/each}
					</datalist>
				</Field>
			{/if}
			<Field id="when" label={t('tasks.when')}>
				<Pick
					id="when"
					bind:value={
						() => schedule.kind,
						(kind) => {
							schedule.kind = kind as Schedule['kind'];
							schedule.every = kind === 'minutes' ? 30 : 6;
						}
					}
					options={repeats.map((kind) => ({
						value: kind,
						label: t(`tasks.${kind}`)
					}))}
				/>
			</Field>
			{#if schedule.kind === 'hourly'}
				<Field id="every" label={t('tasks.every')}>
					<Pick
						id="every"
						bind:value={() => String(schedule.every), (value) => (schedule.every = Number(value))}
						options={EVERY.map((count) => ({
							value: String(count),
							label: count === 1 ? t('tasks.hour_one') : t('tasks.hours', { count })
						}))}
					/>
				</Field>
			{:else if schedule.kind === 'minutes'}
				<Field id="every" label={t('tasks.every')}>
					<Pick
						id="every"
						bind:value={() => String(schedule.every), (value) => (schedule.every = Number(value))}
						options={EVERY_MINUTES.map((count) => ({
							value: String(count),
							label: t('tasks.minute_count', { count })
						}))}
					/>
				</Field>
			{:else}
				{#if schedule.kind === 'weekly'}
					<div class="space-y-2" role="group" aria-label={t('tasks.days')}>
						<Label>{t('tasks.days')}</Label>
						<div class="flex flex-wrap gap-1.5">
							{#each DAYS as day (day)}
								{@const on = schedule.days.includes(day)}
								<Button
									type="button"
									size="sm"
									variant={on ? 'default' : 'outline'}
									aria-pressed={on}
									aria-label={dayName(day, language.current)}
									onclick={() =>
										(schedule.days = on
											? schedule.days.filter((other) => other !== day)
											: [...schedule.days, day])}
								>
									{dayName(day, language.current, 'short')}
								</Button>
							{/each}
						</div>
					</div>
				{/if}
				<div class="space-y-2">
					<Label for="hour">{t('tasks.at')}</Label>
					<TimePick id="hour" bind:hour={schedule.hour} bind:minute={schedule.minute} />
					<p class="text-xs text-muted-foreground">
						{t('tasks.timezone', { zone: timezone.replace('_', ' ') })}
					</p>
				</div>
			{/if}
			<Dialog.Footer>
				<Button type="button" variant="outline" onclick={() => onclose(false)}>
					{t('common.cancel')}
				</Button>
				<Button type="submit" disabled={schedule.kind === 'weekly' && schedule.days.length === 0}>
					{t('common.save')}
				</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
