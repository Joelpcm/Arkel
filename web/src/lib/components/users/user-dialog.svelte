<script lang="ts">
	import { api } from '$lib/api/client';
	import type { Account, Assignment, Role } from '$lib/api/types';
	import { session } from '$lib/auth.svelte';
	import Field from '$lib/components/field.svelte';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import { Button } from '$lib/components/ui/button';
	import * as Dialog from '$lib/components/ui/dialog';
	import { Input } from '$lib/components/ui/input';
	import { t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';
	import RolesEdit from './roles-edit.svelte';

	let {
		account,
		roles,
		onclose,
		onsaved
	}: {
		account: Account | null;
		roles: Role[];
		onclose: () => void;
		onsaved: () => void;
	} = $props();

	// The dialog opens again for each account.
	// svelte-ignore state_referenced_locally
	let form = $state({
		username: account?.username ?? '',
		password: '',
		active: account?.active ?? true,
		twoFactor: true,
		roles: $state.snapshot(account?.roles) ?? [{ role: 'viewer', server: null } as Assignment]
	});
	let own = $derived(account?.id === session.user?.id);

	async function save(event: SubmitEvent) {
		event.preventDefault();
		const { username, password, active, roles, twoFactor } = $state.snapshot(form);
		const done = await attempt(
			() =>
				account
					? api.patch(`/users/${account.id}`, {
							username,
							roles,
							...(own ? {} : { active }),
							...(password ? { password } : {}),
							...(twoFactor ? {} : { two_factor: false })
						})
					: api.post('/users', { username, password, roles }),
			t('common.saved')
		);
		if (done) onsaved();
	}
</script>

<Dialog.Root open onOpenChange={(open) => !open && onclose()}>
	<Dialog.Content class="max-h-[90vh] overflow-y-auto">
		<form class="space-y-5" onsubmit={save} autocomplete="off">
			<Dialog.Header>
				<Dialog.Title>{account ? account.username : t('users.new')}</Dialog.Title>
				<Dialog.Description>{t('users.dialog_text')}</Dialog.Description>
			</Dialog.Header>
			<Field id="username" label={t('users.name')} help={t('users.name_help')}>
				<Input
					id="username"
					bind:value={form.username}
					required
					minlength={3}
					maxlength={32}
					autocomplete="off"
				/>
			</Field>
			{#if !own}
				<Field
					id="user-password"
					label={account ? t('users.new_password') : t('users.password')}
					help={account ? t('users.new_password_help') : t('users.password_help')}
				>
					<Input
						id="user-password"
						type="password"
						bind:value={form.password}
						required={!account}
						minlength={10}
						maxlength={256}
						autocomplete="new-password"
					/>
				</Field>
			{/if}
			<RolesEdit bind:value={form.roles} {roles} />
			{#if account && !own}
				<ToggleRow
					label={t('users.active')}
					help={t('users.active_help')}
					bind:checked={form.active}
				/>
				{#if account.two_factor}
					<ToggleRow
						label={t('two_factor.title')}
						help={t('two_factor.admin_help')}
						bind:checked={form.twoFactor}
					/>
				{/if}
			{/if}
			<Dialog.Footer>
				<Button type="button" variant="outline" onclick={onclose}>{t('common.cancel')}</Button>
				<Button type="submit">{t('common.save')}</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
