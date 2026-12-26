<!-- Who can see the page for people without an account, and what it says. -->
<script lang="ts">
	import { ExternalLink, Globe, RefreshCw } from '@lucide/svelte';
	import { onMount } from 'svelte';
	import { api } from '$lib/api/client';
	import type { PanelSettings } from '$lib/api/types';
	import CopyButton from '$lib/components/copy-button.svelte';
	import Field from '$lib/components/field.svelte';
	import Section from '$lib/components/section.svelte';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import { confirm } from '$lib/confirm.svelte';
	import { t } from '$lib/i18n';
	import { attempt, live } from '$lib/live.svelte';

	let status = $state.raw<PanelSettings['status'] | null>(null);
	let link = $derived(status?.link ? `${location.origin}/status/${status.link}` : '');

	const load = () =>
		attempt(async () => (status = (await api.get<PanelSettings>('/settings')).status));
	onMount(() => void load());

	/** Each switch is saved on its own. */
	async function change(part: Partial<PanelSettings['status']>) {
		await attempt(() => api.put('/settings/status', { ...status!, ...part }), t('common.saved'));
		await load();
	}
	const turn = (enabled: boolean) =>
		// The first time, with everything there is.
		change(
			enabled && !status!.link
				? { enabled, servers: live.servers.map((server) => server.id) }
				: { enabled }
		);
	const choose = (id: string, on: boolean) => {
		const others = status!.servers.filter((other) => other !== id);
		return change({ servers: on ? [...others, id] : others });
	};

	async function renew() {
		const yes = await confirm({
			title: t('status.renew_title'),
			text: t('status.renew_text'),
			action: t('status.renew'),
			danger: true
		});
		if (yes && (await attempt(() => api.post('/settings/status/link'), t('common.saved'))))
			await load();
	}
</script>

<Section icon={Globe} title={t('status.title')} text={t('status.text')}>
	{#if status}
		<div class="space-y-5">
			<ToggleRow
				label={t('status.enabled')}
				help={t('status.enabled_help')}
				checked={status.enabled}
				onchange={turn}
			/>
			{#if status.enabled}
				<Field id="status-link" label={t('status.link')} help={t('status.link_help')}>
					<div class="flex items-center gap-1">
						<Input
							id="status-link"
							readonly
							value={link}
							class="font-mono text-xs"
							onfocus={(event) => event.currentTarget.select()}
						/>
						<CopyButton text={link} />
						<Button
							variant="ghost"
							size="icon"
							class="h-8 w-8 shrink-0"
							href={link}
							target="_blank"
							title={t('status.open')}
							aria-label={t('status.open')}
						>
							<ExternalLink />
						</Button>
						<Button
							variant="ghost"
							size="icon"
							class="h-8 w-8 shrink-0"
							onclick={renew}
							title={t('status.renew')}
							aria-label={t('status.renew')}
						>
							<RefreshCw />
						</Button>
					</div>
				</Field>
				<ToggleRow
					label={t('status.names')}
					help={t('status.names_help')}
					checked={status.names}
					onchange={(names) => change({ names })}
				/>
				<div class="space-y-2" role="group" aria-label={t('status.servers')}>
					<p class="text-sm font-medium">{t('status.servers')}</p>
					{#each live.servers as server (server.id)}
						<ToggleRow
							label={server.name}
							checked={status.servers.includes(server.id)}
							onchange={(on) => choose(server.id, on)}
						/>
					{/each}
				</div>
			{/if}
		</div>
	{/if}
</Section>
