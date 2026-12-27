<!-- What is told in Discord. -->
<script lang="ts">
	import { Bell, Send } from '@lucide/svelte';
	import { api } from '$lib/api/client';
	import type { NoticeKind, PanelSettings } from '$lib/api/types';
	import Field from '$lib/components/field.svelte';
	import Pick from '$lib/components/pick.svelte';
	import Section from '$lib/components/section.svelte';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import { confirm } from '$lib/confirm.svelte';
	import { t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';

	const NOTICES: NoticeKind[] = [
		'down',
		'failed',
		'disk',
		'update',
		'event',
		'join',
		'leave',
		'chat',
		'weekly',
		'care'
	];

	type Discord = PanelSettings['discord'];
	let {
		discord = $bindable(),
		webhook = $bindable(),
		saved,
		onremoved
	}: { discord: Discord; webhook: string; saved: Discord; onremoved: () => unknown } = $props();

	async function remove() {
		const yes = await confirm({
			title: t('discord.remove_title'),
			text: t('discord.remove_text'),
			action: t('discord.remove'),
			danger: true
		});
		if (!yes) return;
		const { events, language, timezone } = saved;
		const body = { events, language, timezone, webhook: '' };
		if (await attempt(() => api.put('/settings/discord', body))) onremoved();
	}

	function toggle(kind: NoticeKind, on: boolean) {
		const events = discord.events.filter((other) => other !== kind);
		// In a fixed order, to notice when nothing really changed.
		discord.events = saved.events
			.concat(NOTICES)
			.filter((other, index, all) => all.indexOf(other) === index)
			.filter((other) => events.includes(other) || (on && other === kind));
	}
</script>

<Section icon={Bell} title={t('discord.title')} text={t('discord.text')}>
	<div class="space-y-5">
		<Field id="webhook" label={t('discord.webhook')} help={t('discord.webhook_help')}>
			<Input
				id="webhook"
				type="password"
				autocomplete="off"
				bind:value={webhook}
				placeholder={discord.configured ? '••••••••••••' : 'https://discord.com/api/webhooks/…'}
			/>
			{#if discord.configured}
				<div class="flex flex-wrap items-center gap-2">
					<p class="flex-1 text-xs text-muted-foreground">{t('discord.configured')}</p>
					<Button
						variant="outline"
						size="sm"
						onclick={() => attempt(() => api.post('/settings/discord/test'), t('discord.tested'))}
					>
						<Send />{t('discord.test')}
					</Button>
					<Button variant="ghost" size="sm" onclick={remove}>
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
					checked={discord.events.includes(kind)}
					onchange={(on) => toggle(kind, on)}
				/>
			{/each}
		</div>
		<Field id="notice-language" label={t('discord.language')}>
			<Pick
				id="notice-language"
				bind:value={() => discord.language, (value) => (discord.language = value as 'es' | 'en')}
				options={(['es', 'en'] as const).map((value) => ({
					value,
					label: t(`language.${value}`)
				}))}
			/>
		</Field>
	</div>
</Section>
