<!-- A map that comes from a mod: which mod, and what the map is called. -->
<script lang="ts">
	import { Search } from '@lucide/svelte';
	import Field from '$lib/components/field.svelte';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import { t } from '$lib/i18n';
	import ModDialog from './mod-dialog.svelte';

	let {
		map = $bindable(''),
		mod = $bindable(null),
		disabled = false
	}: { map?: string; mod?: number | null; disabled?: boolean } = $props();

	let open = $state(false);
	let name = $state('');
</script>

<div class="grid gap-6 md:grid-cols-2">
	<Field id="map-mod" label={t('mods.map_mod')} help={name || t('mods.map_mod_help')}>
		<div class="flex gap-2">
			<Input
				id="map-mod"
				type="number"
				bind:value={
					() => mod ?? '',
					(value) => {
						mod = value ? Number(value) : null;
						name = '';
					}
				}
				required
				min={1}
				max={4294967295}
				{disabled}
			/>
			<Button type="button" variant="outline" {disabled} onclick={() => (open = true)}>
				<Search />{t('mods.find')}
			</Button>
		</div>
	</Field>
	<Field id="map-name" label={t('mods.map_name')} help={t('mods.map_name_help')}>
		<Input
			id="map-name"
			bind:value={map}
			required
			maxlength={63}
			pattern="[A-Za-z0-9_]+"
			placeholder="Svartalfheim_WP"
			autocomplete="off"
			{disabled}
		/>
	</Field>
</div>
{#if open}
	<ModDialog
		chosen={mod ? [mod] : []}
		onpick={(picked) => {
			mod = picked.id;
			name = picked.name;
			open = false;
		}}
		onclose={() => (open = false)}
	/>
{/if}
