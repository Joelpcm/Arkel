<!-- What the panel does on its own to keep the map healthy. -->
<script lang="ts">
	import { HeartPulse, Save } from '@lucide/svelte';
	import { api } from '$lib/api/client';
	import type { Care, Server } from '$lib/api/types';
	import { can } from '$lib/auth.svelte';
	import { clock } from '$lib/clock.svelte';
	import Field from '$lib/components/field.svelte';
	import Pick from '$lib/components/pick.svelte';
	import Section from '$lib/components/section.svelte';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import { Button } from '$lib/components/ui/button';
	import WarnField from '$lib/components/warn-field.svelte';
	import { bytes, duration } from '$lib/format';
	import { t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';

	let { server }: { server: Server } = $props();
	/** Only this: the rest of the server changes all the time. */
	let id = $derived(server.id);

	const HOURS = [6, 12, 24, 48, 72];
	const GIGABYTES = [8, 10, 12, 14, 16, 18, 20, 24, 28, 32, 40, 48, 64];
	const FPS = [5, 10, 15, 20, 25];
	const MINUTES = [5, 10, 15, 30];
	const GB = 1024 ** 3;

	let saved = $state.raw<Care | null>(null);
	let draft = $state<Care | null>(null);
	let saving = $state(false);

	let allowed = $derived(can('tasks.edit', server.id) && can('servers.power', server.id));
	let dirty = $derived(JSON.stringify(draft) !== JSON.stringify(saved));
	/** In GB; the map closes when it gets there. */
	let limit = $derived(server.memory_mb > 0 ? server.memory_mb / 1024 : null);
	let over = $derived(Boolean(draft?.memory && limit !== null && draft.memory_gb >= limit));
	/** Under the limit, from half of it: above it the map would close first. */
	let gigabytes = $derived(
		limit === null
			? GIGABYTES
			: Array.from(
					{ length: Math.ceil(limit) - Math.ceil(limit / 2) },
					(_, i) => Math.ceil(limit / 2) + i
				)
	);
	let up = $derived(server.ready_at === null ? null : clock.now - server.ready_at);
	const path = () => `/servers/${id}/care`;

	/** The usual choices, and the saved one if it is another. */
	const choices = (list: number[], value: number, label: (count: number) => string) =>
		[...new Set([...list, value])]
			.sort((a, b) => a - b)
			.map((count) => ({ value: String(count), label: label(count) }));

	$effect(() => {
		void attempt(async () => {
			saved = await api.get<Care>(path());
			draft = structuredClone(saved);
		});
	});

	async function save() {
		saving = true;
		await attempt(async () => {
			saved = await api.put<Care>(path(), draft);
			draft = structuredClone(saved);
		}, t('common.saved'));
		saving = false;
	}
</script>

{#if draft}
	{@const off = !allowed}
	<Section icon={HeartPulse} title={t('care.title')} text={t('care.text')}>
		<div class="space-y-6">
			<div class="space-y-3">
				<ToggleRow
					label={t('care.idle')}
					help={t('care.idle_help')}
					bind:checked={draft.idle}
					disabled={off}
				/>
				{#if draft.idle}
					<div class="grid gap-4 sm:grid-cols-2 sm:pl-4">
						<Field
							id="care-hours"
							label={t('care.idle_hours')}
							help={up === null ? undefined : t('care.now_up', { time: duration(up) })}
						>
							<Pick
								id="care-hours"
								disabled={off}
								bind:value={
									() => String(draft!.idle_hours), (value) => (draft!.idle_hours = Number(value))
								}
								options={choices(HOURS, draft.idle_hours, (count) =>
									count === 1 ? t('care.hour') : t('care.hours', { count })
								)}
							/>
						</Field>
					</div>
				{/if}
			</div>

			<div class="space-y-3">
				<ToggleRow
					label={t('care.memory')}
					help={t('care.memory_help')}
					bind:checked={draft.memory}
					disabled={off}
					onchange={(on) => {
						if (on && limit !== null && draft!.memory_gb >= limit)
							draft!.memory_gb = Math.max(1, Math.floor(limit * 0.9));
					}}
				/>
				{#if draft.memory}
					<div class="grid gap-4 sm:grid-cols-2 sm:pl-4">
						<Field
							id="care-memory"
							label={t('care.memory_gb')}
							help={server.memory === null
								? undefined
								: t('care.now_memory', { amount: bytes(server.memory) })}
						>
							<Pick
								id="care-memory"
								disabled={off}
								bind:value={
									() => String(draft!.memory_gb), (value) => (draft!.memory_gb = Number(value))
								}
								options={choices(gigabytes, draft.memory_gb, (count) => t('care.gb', { count }))}
							/>
						</Field>
						{#if limit !== null}
							<p
								class="self-center text-xs {over ? 'text-destructive' : 'text-muted-foreground'}"
								role={over ? 'alert' : undefined}
							>
								{t('care.limit', { count: bytes(limit * GB) })}
							</p>
						{/if}
					</div>
				{/if}
			</div>

			<div class="space-y-3">
				<ToggleRow
					label={t('care.slow')}
					help={t('care.slow_help')}
					bind:checked={draft.slow}
					disabled={off}
				/>
				{#if draft.slow}
					<div class="grid gap-4 sm:grid-cols-3 sm:pl-4">
						<Field
							id="care-fps"
							label={t('care.slow_fps')}
							help={server.fps === null ? undefined : t('care.now_fps', { count: server.fps })}
						>
							<Pick
								id="care-fps"
								disabled={off}
								bind:value={
									() => String(draft!.slow_fps), (value) => (draft!.slow_fps = Number(value))
								}
								options={choices(FPS, draft.slow_fps, (count) => t('care.fps', { count }))}
							/>
						</Field>
						<Field id="care-minutes" label={t('care.slow_minutes')}>
							<Pick
								id="care-minutes"
								disabled={off}
								bind:value={
									() => String(draft!.slow_minutes),
									(value) => (draft!.slow_minutes = Number(value))
								}
								options={choices(MINUTES, draft.slow_minutes, (count) =>
									count === 1 ? t('care.minute') : t('care.minutes', { count })
								)}
							/>
						</Field>
						<Field id="care-action" label={t('care.slow_action')}>
							<Pick
								id="care-action"
								disabled={off}
								bind:value={
									() => (draft!.slow_restart ? 'restart' : 'tell'),
									(value) => (draft!.slow_restart = value === 'restart')
								}
								options={[
									{ value: 'tell', label: t('care.tell') },
									{ value: 'restart', label: t('care.restart') }
								]}
							/>
						</Field>
					</div>
				{/if}
			</div>

			{#if draft.idle || draft.memory || (draft.slow && draft.slow_restart)}
				<div class="max-w-sm">
					<WarnField id="care-warn" bind:minutes={draft.minutes} />
				</div>
			{/if}
			<p class="text-xs text-muted-foreground">{t('care.rules')}</p>

			{#if allowed}
				<div class="flex justify-end">
					<Button disabled={!dirty || over || saving} onclick={save}>
						<Save />{t('common.save')}
					</Button>
				</div>
			{/if}
		</div>
	</Section>
{/if}
