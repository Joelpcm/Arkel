<!-- What somebody can do, and where. -->
<script lang="ts">
	import { Plus, Trash2 } from '@lucide/svelte';
	import type { Assignment, Role } from '$lib/api/types';
	import Pick from '$lib/components/pick.svelte';
	import { Button } from '$lib/components/ui/button';
	import { t } from '$lib/i18n';
	import { live } from '$lib/live.svelte';
	import { roleName } from './names';

	let { value = $bindable(), roles }: { value: Assignment[]; roles: Role[] } = $props();

	const places = (role: string, server: string | null) => [
		{ value: '', label: t('users.everywhere') },
		...live.servers
			.filter((other) => role !== 'admin' || other.id === server)
			.map((other) => ({ value: other.id, label: other.name }))
	];
</script>

<div class="space-y-2" role="group" aria-label={t('users.roles')}>
	<p class="text-sm font-medium">{t('users.roles')}</p>
	{#each value as assignment, index (index)}
		<div class="flex items-center gap-2">
			<Pick
				label={t('users.role')}
				class="min-w-0 flex-1"
				value={assignment.role}
				onchange={(role) => {
					assignment.role = role;
					if (role === 'admin') assignment.server = null;
				}}
				options={roles.map((role) => ({ value: role.id, label: roleName(role) }))}
			/>
			<Pick
				label={t('users.where')}
				class="min-w-0 flex-1"
				value={assignment.server ?? ''}
				onchange={(server) => (assignment.server = server || null)}
				options={places(assignment.role, assignment.server)}
			/>
			<Button
				type="button"
				variant="ghost"
				size="icon"
				title={t('users.remove_role')}
				aria-label={t('users.remove_role')}
				onclick={() => value.splice(index, 1)}
			>
				<Trash2 />
			</Button>
		</div>
	{:else}
		<p class="text-sm text-muted-foreground">{t('users.no_roles')}</p>
	{/each}
	<Button
		type="button"
		variant="outline"
		size="sm"
		onclick={() => value.push({ role: 'viewer', server: null })}
	>
		<Plus />{t('users.add_role')}
	</Button>
	<p class="text-xs text-muted-foreground">{t('users.roles_help')}</p>
</div>
