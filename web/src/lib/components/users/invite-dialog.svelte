<!-- A link with which somebody makes their own account. -->
<script lang="ts">
	import { api } from '$lib/api/client';
	import type { Assignment, Role } from '$lib/api/types';
	import CopyButton from '$lib/components/copy-button.svelte';
	import Field from '$lib/components/field.svelte';
	import Pick from '$lib/components/pick.svelte';
	import { Button } from '$lib/components/ui/button';
	import * as Dialog from '$lib/components/ui/dialog';
	import { Input } from '$lib/components/ui/input';
	import { t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';
	import RolesEdit from './roles-edit.svelte';

	let { roles, onclose, onmade }: { roles: Role[]; onclose: () => void; onmade: () => void } =
		$props();

	let given = $state<Assignment[]>([{ role: 'viewer', server: null }]);
	let days = $state('7');
	let link = $state('');

	async function make(event: SubmitEvent) {
		event.preventDefault();
		await attempt(async () => {
			const body = { roles: $state.snapshot(given), days: Number(days) };
			const { token } = await api.post<{ token: string }>('/invitations', body);
			// After the #: browsers do not send that part, so no log keeps it.
			link = `${location.origin}/join#${token}`;
			onmade();
		});
	}
</script>

<Dialog.Root open onOpenChange={(open) => !open && onclose()}>
	<Dialog.Content class="max-h-[90vh] overflow-y-auto">
		<form class="space-y-5" onsubmit={make}>
			<Dialog.Header>
				<Dialog.Title>{t('invite.title')}</Dialog.Title>
				<Dialog.Description>{link ? t('invite.made') : t('invite.text')}</Dialog.Description>
			</Dialog.Header>
			{#if link}
				<Field id="invite-link" label={t('invite.link')} help={t('invite.link_help')}>
					<div class="flex items-center gap-1">
						<Input
							id="invite-link"
							readonly
							value={link}
							class="font-mono text-xs"
							onfocus={(event) => event.currentTarget.select()}
						/>
						<CopyButton text={link} />
					</div>
				</Field>
				<Dialog.Footer>
					<Button type="button" onclick={onclose}>{t('common.close')}</Button>
				</Dialog.Footer>
			{:else}
				<RolesEdit bind:value={given} {roles} />
				<Field id="invite-days" label={t('invite.days')}>
					<Pick
						id="invite-days"
						bind:value={days}
						options={['1', '7', '30'].map((value) => ({
							value,
							label: t(value === '1' ? 'invite.one_day' : 'invite.some_days', { count: value })
						}))}
					/>
				</Field>
				<Dialog.Footer>
					<Button type="button" variant="outline" onclick={onclose}>{t('common.cancel')}</Button>
					<Button type="submit">{t('invite.make')}</Button>
				</Dialog.Footer>
			{/if}
		</form>
	</Dialog.Content>
</Dialog.Root>
