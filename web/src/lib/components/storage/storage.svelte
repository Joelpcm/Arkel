<script lang="ts">
	import { Cloud, HardDrive, Pencil, Plus, ShieldCheck, Trash2 } from '@lucide/svelte';
	import { onMount } from 'svelte';
	import { api } from '$lib/api/client';
	import type { Place, Storage } from '$lib/api/types';
	import { clock } from '$lib/clock.svelte';
	import Field from '$lib/components/field.svelte';
	import Section from '$lib/components/section.svelte';
	import { Button, buttonVariants } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import { confirm } from '$lib/confirm.svelte';
	import { ago, bytes } from '$lib/format';
	import { maybe, t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';
	import PlaceDialog from './place-dialog.svelte';

	let storage = $state<Storage | null>(null);
	let editing = $state<{ place: Place | null } | null>(null);
	let password = $state('');
	let changing = $state(false);
	let working = $state(false);

	const load = () => attempt(async () => (storage = await api.get<Storage>('/places')));
	onMount(() => {
		void load();
		const timer = setInterval(() => void load(), 10_000);
		return () => clearInterval(timer);
	});

	function status(place: Place): string {
		if (!place.enabled) return t('places.off');
		if (place.last_error) return maybe(`error.${place.last_error}`) ?? t('error.place_failed');
		if (place.pending) return t('places.pending', { count: place.pending });
		return place.last_at
			? t('places.fine', { ago: ago(place.last_at, clock.now) })
			: t('places.ready');
	}

	async function forget(place: Place) {
		const yes = await confirm({
			title: t('places.remove_title', { name: place.name }),
			text: t('places.remove_text'),
			action: t('places.remove'),
			danger: true
		});
		if (yes && (await attempt(() => api.delete(`/places/${place.id}`)))) await load();
	}

	async function run(work: () => Promise<unknown>, done: string) {
		working = true;
		const okay = await attempt(work, done);
		working = false;
		if (okay) await load();
		return okay;
	}

	async function savePassword(event: SubmitEvent) {
		event.preventDefault();
		const body = { password };
		if (await run(() => api.put('/panel-backup/password', body), t('common.saved'))) {
			password = '';
			changing = false;
		}
	}
</script>

{#snippet add()}
	<Button variant="outline" onclick={() => (editing = { place: null })}>
		<Plus />{t('places.add')}
	</Button>
{/snippet}

{#if storage}
	<Section icon={Cloud} title={t('places.title')} text={t('places.text')} actions={add}>
		{#if storage.places.length === 0}
			<p class="text-sm text-muted-foreground">{t('places.none')}</p>
		{/if}
		<ul class="divide-y">
			{#each storage.places as place (place.id)}
				<li class="flex flex-wrap items-center gap-x-4 gap-y-2 py-3 first:pt-0 last:pb-0">
					{#if place.place.kind === 'folder'}
						<HardDrive class="h-5 w-5 shrink-0 text-muted-foreground" />
					{:else}
						<Cloud class="h-5 w-5 shrink-0 text-muted-foreground" />
					{/if}
					<div class="min-w-0 flex-1 basis-52">
						<p class="font-medium">{place.name}</p>
						<p class="text-sm text-muted-foreground">
							{t('places.holds', { count: place.copies, size: bytes(place.size) })}
						</p>
						<p
							class="text-xs {place.enabled && place.last_error
								? 'text-red-600 dark:text-red-400'
								: 'text-muted-foreground'}"
						>
							{status(place)}
						</p>
						{#if place.place.kind === 'folder' && storage.folder.same_disk}
							<p class="text-xs text-amber-600 dark:text-amber-500">{t('places.same_disk')}</p>
						{/if}
					</div>
					<div class="flex gap-1">
						<Button
							variant="ghost"
							size="icon"
							aria-label="{t('places.edit')}: {place.name}"
							title={t('places.edit')}
							onclick={() => (editing = { place })}
						>
							<Pencil />
						</Button>
						<Button
							variant="ghost"
							size="icon"
							aria-label="{t('places.remove')}: {place.name}"
							title={t('places.remove')}
							onclick={() => forget(place)}
						>
							<Trash2 />
						</Button>
					</div>
				</li>
			{/each}
		</ul>
	</Section>

	<Section icon={ShieldCheck} title={t('panel_backup.title')} text={t('panel_backup.text')}>
		<div class="space-y-5">
			<p class="text-sm">
				{storage.panel.at
					? t('panel_backup.last', { ago: ago(storage.panel.at, clock.now) })
					: t('panel_backup.never')}
			</p>
			{#if storage.panel.password && !changing}
				<div class="flex flex-wrap gap-2">
					<a
						class={buttonVariants({ variant: 'outline', size: 'sm' })}
						href="/api/v1/panel-backup"
						download
					>
						{t('panel_backup.download')}
					</a>
					<Button
						variant="outline"
						size="sm"
						disabled={working}
						onclick={() => run(() => api.post('/panel-backup'), t('panel_backup.made'))}
					>
						{t('panel_backup.now')}
					</Button>
					<Button variant="ghost" size="sm" onclick={() => (changing = true)}>
						{t('panel_backup.change')}
					</Button>
				</div>
			{:else}
				<form class="space-y-3" onsubmit={savePassword}>
					<Field
						id="recovery"
						label={t('panel_backup.password')}
						help={t('panel_backup.password_help')}
					>
						<Input
							id="recovery"
							type="password"
							autocomplete="new-password"
							minlength={10}
							maxlength={200}
							required
							bind:value={password}
						/>
					</Field>
					<Button type="submit" disabled={working}>{t('common.save')}</Button>
				</form>
			{/if}
		</div>
	</Section>
{/if}

{#if editing && storage}
	<PlaceDialog
		place={editing.place}
		folder={storage.folder.available &&
			!storage.places.some((place) => place.place.kind === 'folder')}
		unset={!storage.folder.available}
		onclose={(saved) => {
			editing = null;
			if (saved) void load();
		}}
	/>
{/if}
