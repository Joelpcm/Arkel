<script lang="ts">
	import { Bell, Download, ExternalLink, Puzzle, Send, Settings } from '@lucide/svelte';
	import { onMount } from 'svelte';
	import { api } from '$lib/api/client';
	import type { NoticeKind, PanelSettings } from '$lib/api/types';
	import Field from '$lib/components/field.svelte';
	import Page from '$lib/components/page.svelte';
	import PageHeader from '$lib/components/page-header.svelte';
	import Pick from '$lib/components/pick.svelte';
	import SaveBar from '$lib/components/save-bar.svelte';
	import Section from '$lib/components/section.svelte';
	import StatusPage from '$lib/components/status-page.svelte';
	import Storage from '$lib/components/storage/storage.svelte';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import WarnField from '$lib/components/warn-field.svelte';
	import { confirm } from '$lib/confirm.svelte';
	import { t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';
	import { clockTime } from '$lib/schedule';

	const NOTICES: NoticeKind[] = [
		'down',
		'failed',
		'disk',
		'update',
		'event',
		'join',
		'leave',
		'chat'
	];

	let saved = $state<PanelSettings | null>(null);
	let form = $state<PanelSettings | null>(null);
	let webhook = $state('');
	let key = $state('');
	let zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
	let changed = (part: keyof PanelSettings) =>
		JSON.stringify(form?.[part]) !== JSON.stringify(saved?.[part]);
	let dirty = $derived(changed('updates') || changed('discord') || webhook !== '' || key !== '');

	async function load() {
		await attempt(async () => {
			saved = await api.get<PanelSettings>('/settings');
			form = $state.snapshot(saved);
			webhook = key = '';
		});
	}
	onMount(() => void load());

	async function save() {
		const { updates, discord } = $state.snapshot(form!);
		const okay = await attempt(async () => {
			if (changed('updates')) await api.put('/settings/updates', updates);
			if (key) await api.put('/settings/curseforge', { key });
			if (changed('discord') || webhook) {
				const { events, language } = discord;
				await api.put('/settings/discord', { events, language, ...(webhook ? { webhook } : {}) });
			}
		}, t('common.saved'));
		if (okay) await load();
	}

	async function removeKey() {
		const yes = await confirm({
			title: t('curseforge.remove_title'),
			text: t('curseforge.remove_text'),
			action: t('curseforge.remove'),
			danger: true
		});
		if (yes && (await attempt(() => api.put('/settings/curseforge', { key: '' })))) await load();
	}

	async function removeWebhook() {
		const yes = await confirm({
			title: t('discord.remove_title'),
			text: t('discord.remove_text'),
			action: t('discord.remove'),
			danger: true
		});
		if (!yes) return;
		const { events, language } = saved!.discord;
		await attempt(() => api.put('/settings/discord', { events, language, webhook: '' }));
		await load();
	}

	function toggle(kind: NoticeKind, on: boolean) {
		const events = form!.discord.events.filter((other) => other !== kind);
		// In a fixed order, to notice when nothing really changed.
		form!.discord.events = saved!.discord.events
			.concat(NOTICES)
			.filter((other, index, all) => all.indexOf(other) === index)
			.filter((other) => events.includes(other) || (on && other === kind));
	}
</script>

<Page>
	<PageHeader icon={Settings} title={t('panel.title')} subtitle={t('panel.subtitle')} />
	{#if form}
		<div class="grid items-start gap-6 pb-20 lg:grid-cols-2">
			<Section icon={Download} title={t('updates.title')}>
				<div class="space-y-5">
					<ToggleRow
						label={t('updates.auto')}
						help={t('updates.auto_help')}
						bind:checked={form.updates.auto}
					/>
					{#if form.updates.auto}
						<Field
							id="hour"
							label={t('updates.when')}
							help={t('updates.when_help', {
								zone: (form.updates.hour === null ? zone : form.updates.timezone).replace('_', ' ')
							})}
						>
							<Pick
								id="hour"
								bind:value={
									() => String(form!.updates.hour ?? ''),
									(value) => {
										form!.updates.hour = value === '' ? null : Number(value);
										form!.updates.timezone = value === '' ? saved!.updates.timezone : zone;
									}
								}
								options={[
									{ value: '', label: t('updates.any_hour') },
									...Array.from({ length: 24 }, (_, hour) => ({
										value: String(hour),
										label: t('updates.from_hour', { time: clockTime(hour, 0) })
									}))
								]}
							/>
						</Field>
						<WarnField bind:minutes={form.updates.minutes} />
					{/if}
					<ToggleRow
						label={t('updates.backup')}
						help={t('updates.backup_help')}
						bind:checked={form.updates.backup}
					/>
				</div>
			</Section>
			<Storage />
			<StatusPage />
			<Section icon={Puzzle} title={t('curseforge.title')} text={t('curseforge.text')}>
				<Field id="curseforge" label={t('curseforge.key')} help={t('curseforge.key_help')}>
					<Input
						id="curseforge"
						type="password"
						autocomplete="off"
						bind:value={key}
						maxlength={200}
						placeholder={form.curseforge ? '••••••••••••' : '$2a$10$…'}
					/>
					<div class="flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
						{t('curseforge.get_key')}
						<a
							class="underline"
							href="https://console.curseforge.com/"
							target="_blank"
							rel="noreferrer"
						>
							console.curseforge.com <ExternalLink class="inline h-3 w-3" />
						</a>
						{#if form.curseforge}
							<span class="flex-1 text-right">{t('curseforge.configured')}</span>
							<Button variant="ghost" size="sm" onclick={removeKey}>
								{t('curseforge.remove')}
							</Button>
						{/if}
					</div>
				</Field>
			</Section>
			<Section icon={Bell} title={t('discord.title')} text={t('discord.text')}>
				<div class="space-y-5">
					<Field id="webhook" label={t('discord.webhook')} help={t('discord.webhook_help')}>
						<Input
							id="webhook"
							type="password"
							autocomplete="off"
							bind:value={webhook}
							placeholder={form.discord.configured
								? '••••••••••••'
								: 'https://discord.com/api/webhooks/…'}
						/>
						{#if form.discord.configured}
							<div class="flex flex-wrap items-center gap-2">
								<p class="flex-1 text-xs text-muted-foreground">{t('discord.configured')}</p>
								<Button
									variant="outline"
									size="sm"
									onclick={() =>
										attempt(() => api.post('/settings/discord/test'), t('discord.tested'))}
								>
									<Send />{t('discord.test')}
								</Button>
								<Button variant="ghost" size="sm" onclick={removeWebhook}>
									{t('discord.remove')}
								</Button>
							</div>
						{/if}
					</Field>
					<div class="space-y-2" role="group" aria-label={t('discord.events')}>
						<p class="text-sm font-medium">{t('discord.events')}</p>
						{#each NOTICES as kind (kind)}
							<ToggleRow
								label={t(`notice.${kind}`)}
								checked={form.discord.events.includes(kind)}
								onchange={(on) => toggle(kind, on)}
							/>
						{/each}
					</div>
					<Field id="notice-language" label={t('discord.language')}>
						<Pick
							id="notice-language"
							bind:value={
								() => form!.discord.language,
								(value) => (form!.discord.language = value as 'es' | 'en')
							}
							options={(['es', 'en'] as const).map((value) => ({
								value,
								label: t(`language.${value}`)
							}))}
						/>
					</Field>
				</div>
			</Section>
		</div>
		<SaveBar
			{dirty}
			onsave={save}
			ondiscard={() => {
				form = $state.snapshot(saved);
				webhook = key = '';
			}}
		/>
	{/if}
</Page>
