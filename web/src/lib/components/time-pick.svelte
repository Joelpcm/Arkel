<script lang="ts">
	import Pick from '$lib/components/pick.svelte';
	import { t } from '$lib/i18n';

	let {
		hour = $bindable(),
		minute = $bindable(),
		id
	}: { hour: number; minute: number; id?: string } = $props();

	const two = (value: number) => ({
		value: String(value),
		label: String(value).padStart(2, '0')
	});
	const hours = Array.from({ length: 24 }, (_, value) => two(value));
	let minutes = $derived(
		[...new Set([0, 5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, minute])]
			.sort((a, b) => a - b)
			.map(two)
	);
</script>

<div class="flex items-center gap-2">
	<Pick
		{id}
		class="w-20"
		label={t('tasks.hour')}
		bind:value={() => String(hour), (value) => (hour = Number(value))}
		options={hours}
	/>
	<span aria-hidden="true">:</span>
	<Pick
		class="w-20"
		label={t('tasks.minute')}
		bind:value={() => String(minute), (value) => (minute = Number(value))}
		options={minutes}
	/>
</div>
