<script lang="ts">
	import { ListFilter, Search } from '@lucide/svelte';
	import type { Setting } from '$lib/api/types';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import { t, type Key } from '$lib/i18n';
	import { CATEGORIES, isChanged, type Values } from '$lib/presets';
	import Pick from './pick.svelte';
	import SettingRow from './setting-row.svelte';

	let {
		settings,
		values,
		disabled = false,
		onchange
	}: {
		settings: Setting[];
		values: Values;
		disabled?: boolean;
		onchange: (key: string, value: string) => void;
	} = $props();

	let query = $state('');
	let category = $state('general');
	let mine = $state(false);

	const plain = (text: string) => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

	let changed = $derived(
		settings.filter((setting) => isChanged(values[setting.key], setting.default))
	);
	let shown = $derived.by(() => {
		const words = plain(query).split(/\s+/).filter(Boolean);
		const from = mine ? changed : settings;
		if (words.length === 0) {
			return mine ? from : from.filter((setting) => setting.category === category);
		}
		return from.filter((setting) => {
			const text = plain(
				`${setting.label.es} ${setting.label.en} ${setting.help?.es ?? ''} ${setting.key}`
			);
			return words.every((word) => text.includes(word));
		});
	});
	let options = $derived(
		CATEGORIES.map((name) => ({ value: name, label: t(`category.${name}` as Key) }))
	);
</script>

<div class="flex flex-col gap-3 sm:flex-row">
	<div class="relative flex-1">
		<Search class="absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 text-muted-foreground" />
		<Input
			type="search"
			class="pl-9"
			placeholder={t('settings.search')}
			aria-label={t('settings.search')}
			bind:value={query}
		/>
	</div>
	<Pick
		bind:value={category}
		{options}
		label={t('settings.category')}
		class="w-full sm:w-64"
		disabled={mine}
	/>
	<Button
		variant={mine ? 'secondary' : 'outline'}
		aria-pressed={mine}
		onclick={() => (mine = !mine)}
	>
		<ListFilter />{t('settings.only_changed', { count: changed.length })}
	</Button>
</div>
<div class="divide-y">
	{#each shown as setting (setting.key)}
		<SettingRow
			{setting}
			{disabled}
			value={values[setting.key] ?? ''}
			onchange={(value) => onchange(setting.key, value)}
		/>
	{:else}
		<p class="py-10 text-center text-sm text-muted-foreground">
			{query ? t('settings.no_results') : t('settings.none_changed')}
		</p>
	{/each}
</div>
