<!-- How often the panel copies the world, without going through the tasks. -->
<script lang="ts">
	import { CalendarSync, TriangleAlert } from '@lucide/svelte';
	import { onMount } from 'svelte';
	import { api } from '$lib/api/client';
	import type { Server, Task } from '$lib/api/types';
	import { can } from '$lib/auth.svelte';
	import Field from '$lib/components/field.svelte';
	import Pick from '$lib/components/pick.svelte';
	import Section from '$lib/components/section.svelte';
	import { buttonVariants } from '$lib/components/ui/button';
	import { date } from '$lib/format';
	import { t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';
	import { hoursBetween } from '$lib/schedule';
	import { backupOptions, newBackupTask, whenText } from './choices';

	let { server, ended }: { server: Server; ended?: string } = $props();

	let tasks = $state<Task[] | null>(null);
	let path = $derived(`/servers/${server.id}/tasks`);
	let mine = $derived((tasks ?? []).filter((task) => task.action.kind === 'backup'));
	let active = $derived(mine.filter((task) => task.enabled));
	let one = $derived(active.length === 1 ? active[0] : null);
	let next = $derived(Math.min(...active.map((task) => task.next_at ?? Infinity)));
	/** How far back the copies reach. */
	let reach = $derived.by(() => {
		const hours = one && hoursBetween(one.schedule);
		if (!hours) return null;
		const total = hours * server.keep_backups;
		return total < 48
			? t('backups.reach_hours', { count: total })
			: t('backups.reach_days', { count: Math.floor(total / 24) });
	});

	async function load() {
		if (!can('tasks.view', server.id)) return;
		await attempt(async () => (tasks = await api.get<Task[]>(path)));
	}
	onMount(() => void load());
	let seen: string | undefined;
	$effect(() => {
		if (seen !== undefined && seen !== ended) void load();
		seen = ended;
	});

	async function choose(schedule: string) {
		const task = active[0] ?? mine[0];
		await attempt(async () => {
			if (!schedule) await api.put(`${path}/${task.id}`, { ...task, enabled: false });
			else if (task) await api.put(`${path}/${task.id}`, { ...task, ...newBackupTask(schedule) });
			else await api.post(path, newBackupTask(schedule));
		}, t('common.saved'));
		await load();
	}

	const KEEP = [3, 5, 10, 20, 30, 50, 100];
	let keep = $derived(
		[...new Set([...KEEP, server.keep_backups])]
			.sort((a, b) => a - b)
			.map((count) => ({ value: String(count), label: t('backups.keep_some', { count }) }))
	);
</script>

{#snippet all()}
	<a class={buttonVariants({ variant: 'outline', size: 'sm' })} href="?tab=tasks">
		{t('backups.see_tasks')}
	</a>
{/snippet}

<Section
	icon={CalendarSync}
	title={t('backups.auto')}
	text={t('backups.auto_text')}
	actions={active.length > 1 ? all : undefined}
>
	<div class="space-y-4">
		<div class="grid gap-4 sm:grid-cols-2">
			{#if tasks}
				<Field id="auto-backup" label={t('backups.how_often')}>
					{#if active.length > 1}
						<ul class="text-sm">
							{#each active as task (task.id)}<li>{whenText(task.schedule)}</li>{/each}
						</ul>
					{:else}
						<Pick
							id="auto-backup"
							value={one?.schedule ?? ''}
							disabled={!can('tasks.edit', server.id)}
							options={backupOptions(one?.schedule)}
							onchange={choose}
						/>
					{/if}
				</Field>
			{/if}
			<Field id="keep" label={t('backups.keep')} help={t('backups.keep_help')}>
				<Pick
					id="keep"
					value={String(server.keep_backups)}
					disabled={!can('servers.edit', server.id)}
					options={keep}
					onchange={(value) =>
						attempt(
							() => api.patch(`/servers/${server.id}`, { keep_backups: Number(value) }),
							t('common.saved')
						)}
				/>
			</Field>
		</div>
		{#if tasks && active.length === 0}
			<p
				class="flex items-start gap-2 rounded-lg border border-amber-500/40 bg-amber-500/10 p-3 text-sm"
			>
				<TriangleAlert class="mt-0.5 h-4 w-4 shrink-0 text-amber-600 dark:text-amber-500" />
				{t('backups.auto_off')}
			</p>
		{:else if Number.isFinite(next)}
			<p class="text-sm text-muted-foreground">
				{t('backups.next', { date: date(next) })}
				{reach}
			</p>
		{/if}
	</div>
</Section>
