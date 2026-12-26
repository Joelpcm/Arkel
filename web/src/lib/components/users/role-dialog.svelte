<script lang="ts">
	import { api } from '$lib/api/client';
	import type { Permission, Role } from '$lib/api/types';
	import { can } from '$lib/auth.svelte';
	import Field from '$lib/components/field.svelte';
	import { Button } from '$lib/components/ui/button';
	import { Checkbox } from '$lib/components/ui/checkbox';
	import * as Dialog from '$lib/components/ui/dialog';
	import { Input } from '$lib/components/ui/input';
	import { t, type Key } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';
	import { roleName } from './names';

	let {
		role,
		permissions,
		onclose,
		onsaved
	}: {
		role: Role | null;
		permissions: Permission[];
		onclose: () => void;
		onsaved: () => void;
	} = $props();

	// The dialog opens again for each role.
	// svelte-ignore state_referenced_locally
	let name = $state(role ? roleName(role) : '');
	// svelte-ignore state_referenced_locally
	let chosen = $state<string[]>([...(role?.permissions ?? ['servers.view'])]);
	/** Everything about a server starts by seeing it. */
	let needsView = $derived(
		permissions.some(
			(one) => one.per_server && one.name !== 'servers.view' && chosen.includes(one.name)
		)
	);
	let groups = $derived([
		{ title: t('roles.on_servers'), list: permissions.filter((one) => one.per_server) },
		{ title: t('roles.on_panel'), list: permissions.filter((one) => !one.per_server) }
	]);

	async function save(event: SubmitEvent) {
		event.preventDefault();
		const body = { name, permissions: $state.snapshot(chosen) };
		const done = await attempt(
			() => (role ? api.put(`/roles/${role.id}`, body) : api.post('/roles', body)),
			t('common.saved')
		);
		if (done) onsaved();
	}
</script>

<Dialog.Root open onOpenChange={(open) => !open && onclose()}>
	<Dialog.Content class="max-h-[90vh] overflow-y-auto sm:max-w-2xl">
		<form class="space-y-5" onsubmit={save}>
			<Dialog.Header>
				<Dialog.Title>{role ? roleName(role) : t('roles.new')}</Dialog.Title>
				<Dialog.Description>{t('roles.dialog_text')}</Dialog.Description>
			</Dialog.Header>
			{#if !role?.builtin}
				<Field id="role-name" label={t('roles.name')}>
					<Input id="role-name" bind:value={name} required maxlength={40} autocomplete="off" />
				</Field>
			{/if}
			{#each groups as group (group.title)}
				<fieldset class="space-y-2">
					<legend class="text-sm font-medium">{group.title}</legend>
					<div class="grid gap-x-4 gap-y-1 sm:grid-cols-2">
						{#each group.list as one (one.name)}
							{@const implied = one.name === 'servers.view' && needsView}
							<label class="flex items-center gap-3 rounded-md p-2 text-sm hover:bg-muted/50">
								<Checkbox
									checked={implied || chosen.includes(one.name)}
									disabled={implied || !can(one.name)}
									onCheckedChange={(on) =>
										(chosen = on
											? [...chosen, one.name]
											: chosen.filter((other) => other !== one.name))}
								/>
								{t(`permission.${one.name}` as Key)}
							</label>
						{/each}
					</div>
				</fieldset>
			{/each}
			<Dialog.Footer>
				<Button type="button" variant="outline" onclick={onclose}>{t('common.cancel')}</Button>
				<Button type="submit">{t('common.save')}</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
