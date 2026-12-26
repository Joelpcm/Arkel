<!-- Backup of the panel itself, protected with a password. -->
<script lang="ts">
	import { ShieldCheck } from '@lucide/svelte';
	import { onMount } from 'svelte';
	import { api } from '$lib/api/client';
	import type { Storage } from '$lib/api/types';
	import { clock } from '$lib/clock.svelte';
	import Field from '$lib/components/field.svelte';
	import Section from '$lib/components/section.svelte';
	import { Button, buttonVariants } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import { ago } from '$lib/format';
	import { t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';

	let panel = $state.raw<Storage['panel'] | null>(null);
	let password = $state('');
	let changing = $state(false);
	let working = $state(false);

	const load = () => attempt(async () => (panel = (await api.get<Storage>('/places')).panel));
	onMount(() => void load());

	async function run(work: () => Promise<unknown>, done: string) {
		working = true;
		const okay = await attempt(work, done);
		working = false;
		if (okay) await load();
		return okay;
	}

	async function savePassword(event: SubmitEvent) {
		event.preventDefault();
		const body = { password };
		if (await run(() => api.put('/panel-backup/password', body), t('common.saved'))) {
			password = '';
			changing = false;
		}
	}
</script>

{#if panel}
	<Section icon={ShieldCheck} title={t('panel_backup.title')} text={t('panel_backup.text')}>
		<div class="space-y-5">
			<p class="text-sm">
				{panel.at
					? t('panel_backup.last', { ago: ago(panel.at, clock.now) })
					: t('panel_backup.never')}
			</p>
			{#if panel.password && !changing}
				<div class="flex flex-wrap gap-2">
					<a
						class={buttonVariants({ variant: 'outline', size: 'sm' })}
						href="/api/v1/panel-backup"
						download
					>
						{t('panel_backup.download')}
					</a>
					<Button
						variant="outline"
						size="sm"
						disabled={working}
						onclick={() => run(() => api.post('/panel-backup'), t('panel_backup.made'))}
					>
						{t('panel_backup.now')}
					</Button>
					<Button variant="ghost" size="sm" onclick={() => (changing = true)}>
						{t('panel_backup.change')}
					</Button>
				</div>
			{:else}
				<form class="space-y-3" onsubmit={savePassword}>
					<Field
						id="recovery"
						label={t('panel_backup.password')}
						help={t('panel_backup.password_help')}
					>
						<Input
							id="recovery"
							type="password"
							autocomplete="new-password"
							minlength={10}
							maxlength={200}
							required
							bind:value={password}
						/>
					</Field>
					<Button type="submit" disabled={working}>{t('common.save')}</Button>
				</form>
			{/if}
		</div>
	</Section>
{/if}
