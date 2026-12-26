<script lang="ts">
	import { api } from '$lib/api/client';
	import type { Place, PlaceConfig } from '$lib/api/types';
	import Field from '$lib/components/field.svelte';
	import Pick from '$lib/components/pick.svelte';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import { Button } from '$lib/components/ui/button';
	import * as Dialog from '$lib/components/ui/dialog';
	import { Input } from '$lib/components/ui/input';
	import { t, type Key } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';

	let {
		place,
		folder,
		unset,
		onclose
	}: { place: Place | null; folder: boolean; unset: boolean; onclose: (saved: boolean) => void } =
		$props();

	type Kind = PlaceConfig['kind'];
	const KEEP = [3, 5, 10, 20, 30, 50, 100];
	/** Where each service is, so that nobody has to look for it. */
	const SERVICES = {
		b2: { address: 'https://s3.eu-central-003.backblazeb2.com', region: 'eu-central-003' },
		r2: { address: 'https://ID.r2.cloudflarestorage.com', region: 'auto' },
		aws: { address: 'https://s3.eu-west-1.amazonaws.com', region: 'eu-west-1' },
		other: { address: '', region: 'us-east-1' }
	};

	// The dialog opens again for each place.
	/* svelte-ignore state_referenced_locally */
	const old = place;
	/* svelte-ignore state_referenced_locally */
	const kinds: Kind[] = old
		? [old.place.kind]
		: [...(folder ? ['folder' as const] : []), 's3', 'webdav'];

	let kind = $state<Kind>(kinds[0]);
	let service = $state<keyof typeof SERVICES>(old ? 'other' : 'b2');
	let name = $state(old?.name ?? '');
	let keep = $state(old?.keep ?? 10);
	let enabled = $state(old?.enabled ?? true);
	let sending = $state(false);
	let s3 = $state(
		old?.place.kind === 's3'
			? { ...old.place }
			: {
					kind: 's3' as const,
					endpoint: SERVICES.b2.address,
					region: SERVICES.b2.region,
					bucket: '',
					access_key: '',
					secret_key: ''
				}
	);
	let webdav = $state(
		old?.place.kind === 'webdav'
			? { ...old.place }
			: { kind: 'webdav' as const, url: '', username: '', password: '' }
	);
	let hidden = $derived(old ? '••••••••••••' : '');

	async function save(event: SubmitEvent) {
		event.preventDefault();
		const config = kind === 's3' ? s3 : kind === 'webdav' ? webdav : { kind };
		const body = {
			name: name.trim() || t(`places.kind.${kind}`),
			keep,
			enabled,
			place: $state.snapshot(config)
		};
		sending = true;
		const done = await attempt(
			() => (old ? api.put(`/places/${old.id}`, body) : api.post('/places', body)),
			t('places.saved')
		);
		sending = false;
		if (done) onclose(true);
	}
</script>

<Dialog.Root open onOpenChange={(open) => !open && onclose(false)}>
	<Dialog.Content class="max-h-[90dvh] overflow-y-auto">
		<form class="space-y-5" onsubmit={save}>
			<Dialog.Header>
				<Dialog.Title>{old ? t('places.edit') : t('places.add')}</Dialog.Title>
				<Dialog.Description>{t('places.dialog_text')}</Dialog.Description>
			</Dialog.Header>
			{#if !old}
				<Field id="place-kind" label={t('places.where')} help={t(`places.help.${kind}`)}>
					<Pick
						id="place-kind"
						bind:value={() => kind, (value) => (kind = value as Kind)}
						options={kinds.map((value) => ({ value, label: t(`places.kind.${value}`) }))}
					/>
				</Field>
				{#if unset}
					<p class="text-xs text-muted-foreground">{t('places.no_folder')}</p>
				{/if}
			{/if}
			<Field id="place-name" label={t('places.name')}>
				<Input
					id="place-name"
					bind:value={name}
					maxlength={60}
					placeholder={t(`places.kind.${kind}`)}
				/>
			</Field>
			{#if kind === 's3'}
				{#if !old}
					<Field id="s3-service" label={t('places.service')}>
						<Pick
							id="s3-service"
							bind:value={
								() => service,
								(value) => {
									service = value as typeof service;
									s3.endpoint = SERVICES[service].address;
									s3.region = SERVICES[service].region;
								}
							}
							options={Object.keys(SERVICES).map((value) => ({
								value,
								label: t(`places.service.${value}` as Key)
							}))}
						/>
					</Field>
				{/if}
				<Field id="s3-endpoint" label={t('places.endpoint')} help={t('places.endpoint_help')}>
					<Input id="s3-endpoint" bind:value={s3.endpoint} maxlength={300} required />
				</Field>
				<div class="grid gap-4 sm:grid-cols-2">
					<Field id="s3-bucket" label={t('places.bucket')} help={t('places.bucket_help')}>
						<Input id="s3-bucket" bind:value={s3.bucket} maxlength={63} required />
					</Field>
					<Field id="s3-region" label={t('places.region')}>
						<Input id="s3-region" bind:value={s3.region} maxlength={40} />
					</Field>
				</div>
				<Field id="s3-key" label={t('places.access_key')}>
					<Input
						id="s3-key"
						bind:value={s3.access_key}
						maxlength={200}
						autocomplete="off"
						required
					/>
				</Field>
				<Field id="s3-secret" label={t('places.secret_key')}>
					<Input
						id="s3-secret"
						type="password"
						bind:value={s3.secret_key}
						maxlength={200}
						autocomplete="new-password"
						placeholder={hidden}
						required={!old || s3.endpoint !== (old.place as typeof s3).endpoint}
					/>
				</Field>
			{:else if kind === 'webdav'}
				<Field id="dav-url" label={t('places.url')} help={t('places.url_help')}>
					<Input
						id="dav-url"
						bind:value={webdav.url}
						maxlength={300}
						placeholder="https://nube.example/remote.php/dav/files/usuario"
						required
					/>
				</Field>
				<Field id="dav-user" label={t('places.username')}>
					<Input
						id="dav-user"
						bind:value={webdav.username}
						maxlength={200}
						autocomplete="off"
						required
					/>
				</Field>
				<Field id="dav-password" label={t('places.password')} help={t('places.password_help')}>
					<Input
						id="dav-password"
						type="password"
						bind:value={webdav.password}
						maxlength={200}
						autocomplete="new-password"
						placeholder={hidden}
						required={!old || webdav.url !== (old.place as typeof webdav).url}
					/>
				</Field>
			{/if}
			<Field id="place-keep" label={t('places.keep')} help={t('places.keep_help')}>
				<Pick
					id="place-keep"
					bind:value={() => String(keep), (value) => (keep = Number(value))}
					options={[...new Set([...KEEP, keep])]
						.sort((a, b) => a - b)
						.map((count) => ({ value: String(count), label: t('backups.keep_some', { count }) }))}
				/>
			</Field>
			{#if old}<ToggleRow label={t('places.enabled')} bind:checked={enabled} />{/if}
			<Dialog.Footer>
				<Button type="button" variant="outline" onclick={() => onclose(false)}>
					{t('common.cancel')}
				</Button>
				<Button type="submit" disabled={sending}>
					{sending ? t('places.trying') : t('common.save')}
				</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
