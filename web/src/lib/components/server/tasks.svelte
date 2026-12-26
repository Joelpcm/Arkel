<script lang="ts">
	import { CalendarClock, Pencil, Play, Plus, Trash2 } from '@lucide/svelte';
	import { onMount } from 'svelte';
	import { api } from '$lib/api/client';
	import type { Server, Task } from '$lib/api/types';
	import { can } from '$lib/auth.svelte';
	import { clock } from '$lib/clock.svelte';
	import Empty from '$lib/components/empty.svelte';
	import Section from '$lib/components/section.svelte';
	import { Button } from '$lib/components/ui/button';
	import { Switch } from '$lib/components/ui/switch';
	import { confirm } from '$lib/confirm.svelte';
	import { ago, date } from '$lib/format';
	import { language, maybe, t } from '$lib/i18n';
	import { attempt, finished, running } from '$lib/live.svelte';
	import { clockTime, dayName, fromCron } from '$lib/schedule';
	import TaskDialog from './task-dialog.svelte';

	let { server }: { server: Server } = $props();

	let list = $state<Task[] | null>(null);
	let editing = $state<{ task: Task | null } | null>(null);
	let path = $derived(`/servers/${server.id}/tasks`);
	let editable = $derived(can('tasks.edit', server.id));
	let busy = $derived(running(server.id) !== undefined);
	let ended = $derived(finished(server.id));

	async function load() {
		await attempt(async () => (list = await api.get<Task[]>(path)));
	}
	onMount(() => {
		void load();
		// A task with nothing to do ends without an operation.
		const timer = setInterval(() => void load(), 30_000);
		return () => clearInterval(timer);
	});
	let seen: string | undefined;
	$effect(() => {
		if (seen !== undefined && seen !== ended) void load();
		seen = ended;
	});

	function when(task: Task): string {
		const schedule = fromCron(task.schedule);
		if (!schedule) return task.schedule;
		const { kind, every, hour, minute, days } = schedule;
		if (kind === 'minutes') return t('tasks.on_minutes', { count: every });
		if (kind === 'hourly') {
			const hours = every === 1 ? t('tasks.hour_one') : t('tasks.hours', { count: every });
			return t('tasks.on_hourly', { hours });
		}
		const time = clockTime(hour, minute);
		if (kind === 'daily') return t('tasks.on_daily', { time });
		const names = days.map((day) => dayName(day, language.current));
		const list = new Intl.ListFormat(language.current).format(names);
		return t('tasks.on_weekly', { days: list[0].toUpperCase() + list.slice(1), time });
	}

	function what({ action }: Task): string {
		const name = t(`action.${action.kind}`);
		if (action.kind === 'message') return `${name}: «${action.text}»`;
		if (action.kind === 'command') return `${name}: ${action.command}`;
		return name;
	}

	async function toggle(task: Task, enabled: boolean) {
		await attempt(() => api.put(`${path}/${task.id}`, { ...task, enabled }));
		await load();
	}

	async function run(task: Task) {
		await attempt(() => api.post(`${path}/${task.id}/run`), t('tasks.started'));
		setTimeout(load, 1500);
	}

	async function remove(task: Task) {
		const yes = await confirm({
			title: t('tasks.delete_title'),
			text: `${what(task)}. ${when(task)}`,
			action: t('tasks.delete'),
			danger: true
		});
		if (yes && (await attempt(() => api.delete(`${path}/${task.id}`)))) await load();
	}
</script>

{#snippet add()}
	{#if editable}
		<Button onclick={() => (editing = { task: null })}><Plus />{t('tasks.new')}</Button>
	{/if}
{/snippet}

{#if list?.length === 0}
	<Empty icon={CalendarClock} title={t('tasks.none')} text={t('tasks.none_text')}>
		{@render add()}
	</Empty>
{:else if list}
	<Section icon={CalendarClock} title={t('server.tasks')} text={t('tasks.text')} actions={add}>
		<ul class="divide-y">
			{#each list as task (task.id)}
				<li class="flex flex-wrap items-center gap-x-4 gap-y-2 py-3 first:pt-0 last:pb-0">
					<Switch
						checked={task.enabled}
						disabled={!editable}
						onCheckedChange={(on) => toggle(task, on)}
						aria-label={t('tasks.enabled')}
					/>
					<div class="min-w-0 flex-1 basis-60">
						<p class="font-medium">{what(task)}</p>
						<p class="text-sm text-muted-foreground">{when(task)}</p>
						<p class="text-xs text-muted-foreground">
							{#if !task.enabled}{t('tasks.paused')}{:else if task.next_at}{t('tasks.next', {
									date: date(task.next_at)
								})}{/if}
						</p>
						{#if task.last_status && task.last_at}
							<p
								class="text-xs {task.last_status === 'failed'
									? 'text-red-600 dark:text-red-400'
									: 'text-muted-foreground'}"
							>
								{t(`tasks.last.${task.last_status}`, { ago: ago(task.last_at, clock.now) })}
								{#if task.last_error}
									· {maybe(`error.${task.last_error}`) ?? task.last_error}
								{/if}
							</p>
						{/if}
					</div>
					{#if editable}
						<div class="ml-auto flex gap-1">
							<Button
								variant="ghost"
								size="icon"
								disabled={busy}
								aria-label={t('tasks.run')}
								title={t('tasks.run')}
								onclick={() => run(task)}
							>
								<Play />
							</Button>
							<Button
								variant="ghost"
								size="icon"
								aria-label={t('tasks.edit')}
								title={t('tasks.edit')}
								onclick={() => (editing = { task })}
							>
								<Pencil />
							</Button>
							<Button
								variant="ghost"
								size="icon"
								aria-label={t('tasks.delete')}
								title={t('tasks.delete')}
								onclick={() => remove(task)}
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
	<TaskDialog
		{server}
		task={editing.task}
		onclose={(saved) => {
			editing = null;
			if (saved) void load();
		}}
	/>
{/if}
