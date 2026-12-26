<script lang="ts">
	import Field from '$lib/components/field.svelte';
	import Pick from '$lib/components/pick.svelte';
	import { t } from '$lib/i18n';

	let { minutes = $bindable(), id = 'warn' }: { minutes: number; id?: string } = $props();

	const CHOICES = [0, 1, 2, 5, 10, 15, 30, 60];
	function label(count: number): string {
		if (count === 0) return t('warn.none');
		return count === 1 ? t('warn.minute') : t('warn.minutes', { count });
	}
</script>

<Field {id} label={t('warn.label')} help={t('warn.help')}>
	<Pick
		{id}
		bind:value={() => String(minutes), (value) => (minutes = Number(value))}
		options={[...new Set([...CHOICES, minutes])]
			.sort((a, b) => a - b)
			.map((count) => ({ value: String(count), label: label(count) }))}
	/>
</Field>
