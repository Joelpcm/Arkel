<script lang="ts">
	import { Search } from '@lucide/svelte';
	import type { Setting } from '$lib/api/types';
	import { Input } from '$lib/components/ui/input';
	import { t, type Key } from '$lib/i18n';
	import { CATEGORIES, type Values } from '$lib/presets';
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

	const plain = (text: string) => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

	let shown = $derived.by(() => {
		const words = plain(query).split(/\s+/).filter(Boolean);
		if (words.length === 0) {
			return settings.filter((setting) =>
				category === 'changed' ? values[setting.key] : setting.category === category
			);
		}
		return settings.filter((setting) => {
			const text = plain(
				`${setting.label.es} ${setting.label.en} ${setting.help?.es ?? ''} ${setting.key}`
			);
			return words.every((word) => text.includes(word));
		});
	});
	let changed = $derived(settings.filter((setting) => values[setting.key]).length);
	let options = $derived([
		{ value: 'changed', label: `${t('category.changed')} (${changed})` },
		...CATEGORIES.map((name) => ({ value: name, label: t(`category.${name}` as Key) }))
	]);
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
	<Pick bind:value={category} {options} label={t('settings.category')} class="w-full sm:w-64" />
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
