<script lang="ts">
	import { Eye, EyeOff, Undo2 } from '@lucide/svelte';
	import type { GameClass } from '$lib/api/types';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import { Button } from '$lib/components/ui/button';
	import { Switch } from '$lib/components/ui/switch';
	import { label, type Editor } from '$lib/classes';
	import { t } from '$lib/i18n';
	import { byClass, changeAll, flag, isTrue, make, put, quote, text, type Node } from '$lib/rules';
	import ClassList from './class-list.svelte';
	import ClassName from './class-name.svelte';
	import Number from './number.svelte';

	let { rules, values, classes, disabled, onrules, onchange }: Editor = $props();

	const KEY = 'OverrideNamedEngramEntries';
	const AUTO = 'EngramEntryAutoUnlocks';
	const NAME = 'EngramClassName';

	let entries = $derived(byClass(rules[KEY], NAME));
	let autos = $derived(byClass(rules[AUTO], NAME));
	let used = $derived(new Set([...entries.keys(), ...autos.keys()]));
	/** The ones that are not in the list are hidden. */
	let only = $derived(isTrue(values.bOnlyAllowSpecifiedEngrams ?? ''));

	const available = (name: string) => {
		const entry = entries.get(name);
		return entry ? !isTrue(text(entry, 'EngramHidden')) : !only;
	};
	const field = (name: string, key: string) => text(entries.get(name) ?? '', key);

	/** Without anything special, the engram does not need to be in the list. */
	function tidy(node: Node): Node | null {
		return node.length > 1 || only ? node : null;
	}
	function set(names: string[], key: string, value: string) {
		const nodes = names.map((name): [string, Node | null] => {
			const old = entries.get(name) ?? make({ [NAME]: quote(name) });
			return [name, tidy(put(old, key, value))];
		});
		onrules(KEY, changeAll(rules[KEY], NAME, new Map(nodes)));
	}
	const allow = (names: string[], yes: boolean) =>
		set(names, 'EngramHidden', yes ? (only ? 'False' : '') : 'True');

	function auto(name: string, level: string) {
		const node = level
			? put(autos.get(name) ?? make({ [NAME]: quote(name) }), 'LevelToAutoUnlock', level)
			: null;
		onrules(AUTO, changeAll(rules[AUTO], NAME, new Map([[name, node]])));
	}
	function reset(names: string[]) {
		const none = new Map(names.map((name) => [name, null]));
		onrules(KEY, changeAll(rules[KEY], NAME, none));
		onrules(AUTO, changeAll(rules[AUTO], NAME, none));
	}
	const namesOf = (list: GameClass[]) => list.map((item) => item.class);
</script>

<div class="mb-5 grid gap-3 md:grid-cols-2">
	<ToggleRow
		label={t('engrams.all')}
		help={t('engrams.all_help')}
		{disabled}
		bind:checked={
			() => isTrue(values.bAutoUnlockAllEngrams ?? ''),
			(on) => onchange('bAutoUnlockAllEngrams', on ? 'True' : '')
		}
	/>
	<ToggleRow
		label={t('engrams.only')}
		help={t('engrams.only_help')}
		{disabled}
		bind:checked={() => only, (on) => onchange('bOnlyAllowSpecifiedEngrams', on ? 'True' : '')}
	/>
</div>

<ClassList kind="engrams" classes={classes.engrams} {used}>
	{#snippet tools(shown)}
		{#if !disabled && shown.length > 0}
			<Button variant="outline" size="sm" onclick={() => allow(namesOf(shown), true)}>
				<Eye />{t('engrams.allow_shown')}
			</Button>
			<Button variant="outline" size="sm" onclick={() => allow(namesOf(shown), false)}>
				<EyeOff />{t('engrams.hide_shown')}
			</Button>
			<Button variant="outline" size="sm" onclick={() => reset(namesOf(shown))}>
				<Undo2 />{t('rules.reset_shown')}
			</Button>
		{/if}
	{/snippet}
	{#snippet row(item)}
		{@const name = item.class}
		{@const about = label(item)}
		<div class="flex flex-wrap items-end gap-x-4 gap-y-3">
			<div class="flex min-w-0 flex-1 basis-64 items-center gap-3 self-center">
				<Switch
					checked={available(name)}
					{disabled}
					onCheckedChange={(on) => allow([name], on)}
					aria-label={t('engrams.available', { name: about })}
					title={t('engrams.available', { name: about })}
				/>
				<div class="min-w-0 {available(name) ? '' : 'opacity-50'}">
					<ClassName {item} changed={used.has(name)} />
				</div>
			</div>
			<Number
				class="w-24"
				label={t('engrams.points')}
				{about}
				step="1"
				value={field(name, 'EngramPointsCost')}
				{disabled}
				onchange={(value) => set([name], 'EngramPointsCost', value)}
			/>
			<Number
				class="w-24"
				label={t('engrams.level')}
				{about}
				step="1"
				value={field(name, 'EngramLevelRequirement')}
				{disabled}
				onchange={(value) => set([name], 'EngramLevelRequirement', value)}
			/>
			<Number
				class="w-28"
				label={t('engrams.auto')}
				{about}
				step="1"
				placeholder={t('engrams.never')}
				value={text(autos.get(name) ?? '', 'LevelToAutoUnlock')}
				{disabled}
				onchange={(value) => auto(name, value)}
			/>
			<label class="space-y-1">
				<span class="block text-xs text-muted-foreground">{t('engrams.free')}</span>
				<span class="flex h-8 items-center">
					<Switch
						checked={isTrue(field(name, 'RemoveEngramPreReq'))}
						{disabled}
						onCheckedChange={(on) => set([name], 'RemoveEngramPreReq', on ? flag(on) : '')}
						aria-label="{t('engrams.free')}, {about}"
					/>
				</span>
			</label>
			<Button
				variant="ghost"
				size="icon"
				class="h-8 w-8 {used.has(name) ? '' : 'invisible'}"
				{disabled}
				onclick={() => reset([name])}
				title={t('settings.reset')}
				aria-label="{t('settings.reset')}: {about}"
			>
				<Undo2 />
			</Button>
		</div>
	{/snippet}
</ClassList>
