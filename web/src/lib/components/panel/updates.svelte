<!-- When the servers are updated on their own. -->
<script lang="ts">
	import { Download } from '@lucide/svelte';
	import type { PanelSettings } from '$lib/api/types';
	import Field from '$lib/components/field.svelte';
	import Pick from '$lib/components/pick.svelte';
	import Section from '$lib/components/section.svelte';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import WarnField from '$lib/components/warn-field.svelte';
	import { t } from '$lib/i18n';
	import { clockTime } from '$lib/schedule';

	type Updates = PanelSettings['updates'];
	let { updates = $bindable(), saved }: { updates: Updates; saved: Updates } = $props();
	const zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
</script>

<Section icon={Download} title={t('updates.title')}>
	<div class="space-y-5">
		<ToggleRow
			label={t('updates.auto')}
			help={t('updates.auto_help')}
			bind:checked={updates.auto}
		/>
		<Field id="verify" label={t('updates.verify')} help={t('updates.verify_help')}>
			<Pick
				id="verify"
				bind:value={updates.verify}
				options={(['never', 'weekly', 'monthly'] as const).map((value) => ({
					value,
					label: t(`updates.verify_${value}`)
				}))}
			/>
		</Field>
		<ToggleRow
			label={t('updates.verify_after')}
			help={t('updates.verify_after_help')}
			bind:checked={updates.verify_after}
		/>
		{#if updates.auto || updates.verify !== 'never'}
			<Field
				id="hour"
				label={t('updates.when')}
				help={t('updates.when_help', {
					zone: (updates.hour === null ? zone : updates.timezone).replace('_', ' ')
				})}
			>
				<Pick
					id="hour"
					bind:value={
						() => String(updates.hour ?? ''),
						(value) => {
							updates.hour = value === '' ? null : Number(value);
							updates.timezone = value === '' ? saved.timezone : zone;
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
			<WarnField bind:minutes={updates.minutes} />
		{/if}
		<ToggleRow
			label={t('updates.backup')}
			help={t('updates.backup_help')}
			bind:checked={updates.backup}
		/>
	</div>
</Section>
