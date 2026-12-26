<!-- The key to search for mods in CurseForge. -->
<script lang="ts">
	import { ExternalLink, Puzzle } from '@lucide/svelte';
	import { api } from '$lib/api/client';
	import Field from '$lib/components/field.svelte';
	import Section from '$lib/components/section.svelte';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import { confirm } from '$lib/confirm.svelte';
	import { t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';

	let {
		key = $bindable(),
		configured,
		onremoved
	}: { key: string; configured: boolean; onremoved: () => unknown } = $props();

	async function remove() {
		const yes = await confirm({
			title: t('curseforge.remove_title'),
			text: t('curseforge.remove_text'),
			action: t('curseforge.remove'),
			danger: true
		});
		if (yes && (await attempt(() => api.put('/settings/curseforge', { key: '' })))) onremoved();
	}
</script>

<Section icon={Puzzle} title={t('curseforge.title')} text={t('curseforge.text')}>
	<Field id="curseforge" label={t('curseforge.key')} help={t('curseforge.key_help')}>
		<Input
			id="curseforge"
			type="password"
			autocomplete="off"
			bind:value={key}
			maxlength={200}
			placeholder={configured ? '••••••••••••' : '$2a$10$…'}
		/>
		<div class="flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
			{t('curseforge.get_key')}
			<a class="underline" href="https://console.curseforge.com/" target="_blank" rel="noreferrer">
				console.curseforge.com <ExternalLink class="inline h-3 w-3" />
			</a>
			{#if configured}
				<span class="flex-1 text-right">{t('curseforge.configured')}</span>
				<Button variant="ghost" size="sm" onclick={remove}>
					{t('curseforge.remove')}
				</Button>
			{/if}
		</div>
	</Field>
</Section>
