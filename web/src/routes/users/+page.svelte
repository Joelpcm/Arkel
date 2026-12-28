<script lang="ts">
	import { Link, Mail, Pencil, Plus, ShieldCheck, Trash2, UserPlus, Users } from '@lucide/svelte';
	import { onMount } from 'svelte';
	import { api } from '$lib/api/client';
	import type { Account, Assignment, Invitation, Permission, Role } from '$lib/api/types';
	import { session } from '$lib/auth.svelte';
	import { clock } from '$lib/clock.svelte';
	import Page from '$lib/components/page.svelte';
	import PageHeader from '$lib/components/page-header.svelte';
	import Section from '$lib/components/section.svelte';
	import { Badge } from '$lib/components/ui/badge';
	import { Button } from '$lib/components/ui/button';
	import InviteDialog from '$lib/components/users/invite-dialog.svelte';
	import { roleName } from '$lib/components/users/names';
	import RoleDialog from '$lib/components/users/role-dialog.svelte';
	import UserDialog from '$lib/components/users/user-dialog.svelte';
	import { confirm } from '$lib/confirm.svelte';
	import { ago, duration } from '$lib/format';
	import { t } from '$lib/i18n';
	import { attempt, live } from '$lib/live.svelte';

	let accounts = $state<Account[]>([]);
	let invitations = $state<Invitation[]>([]);
	let roles = $state<Role[]>([]);
	let permissions = $state<Permission[]>([]);
	let account = $state<{ value: Account | null } | null>(null);
	let inviting = $state(false);
	let role = $state<{ value: Role | null } | null>(null);

	async function load() {
		await attempt(async () => {
			const [list, invited, all] = await Promise.all([
				api.get<Account[]>('/users'),
				api.get<Invitation[]>('/invitations'),
				api.get<{ roles: Role[]; permissions: Permission[] }>('/roles')
			]);
			accounts = list;
			invitations = invited;
			({ roles, permissions } = all);
		});
	}
	onMount(() => void load());

	function describe({ role: id, server }: Assignment): string {
		const found = roles.find((one) => one.id === id);
		const name = found ? roleName(found) : id;
		if (!server) return name;
		return `${name}: ${live.servers.find((one) => one.id === server)?.name ?? '?'}`;
	}

	const holders = (id: string) =>
		accounts.filter((one) => one.roles.some((assignment) => assignment.role === id)).length;

	async function removeAccount(one: Account) {
		const yes = await confirm({
			title: t('users.delete_title', { name: one.username }),
			text: t('users.delete_text'),
			action: t('users.delete'),
			danger: true
		});
		if (yes && (await attempt(() => api.delete(`/users/${one.id}`)))) await load();
	}

	async function removeInvitation(one: Invitation) {
		const yes = await confirm({
			title: t('invite.delete_title'),
			text: t('invite.delete_text'),
			action: t('invite.delete'),
			danger: true
		});
		if (yes && (await attempt(() => api.delete(`/invitations/${one.id}`)))) await load();
	}

	async function removeRole(one: Role) {
		const yes = await confirm({
			title: t('roles.delete_title', { name: one.name }),
			text: t('roles.delete_text', { count: holders(one.id) }),
			action: t('roles.delete'),
			danger: true
		});
		if (yes && (await attempt(() => api.delete(`/roles/${one.id}`)))) await load();
	}

	function saved() {
		account = role = null;
		void load();
	}
</script>

<Page>
	<PageHeader icon={Users} title={t('users.title')} subtitle={t('users.subtitle')}>
		{#snippet actions()}
			<Button variant="outline" onclick={() => (inviting = true)}><Link />{t('invite.new')}</Button>
			<Button onclick={() => (account = { value: null })}><UserPlus />{t('users.new')}</Button>
		{/snippet}
	</PageHeader>

	<Section icon={Users} title={t('users.people')}>
		<ul class="divide-y rounded-lg border">
			{#each accounts as one (one.id)}
				<li class="flex items-center gap-3 p-3">
					<div class={['min-w-0 flex-1 space-y-1', !one.active && 'opacity-60']}>
						<p class="flex flex-wrap items-center gap-2 font-medium">
							{one.username}
							{#if one.id === session.user?.id}
								<span class="text-xs font-normal text-muted-foreground">{t('users.you')}</span>
							{/if}
							{#if one.two_factor}<Badge variant="outline">{t('two_factor.badge')}</Badge>{/if}
							{#if !one.active}<Badge variant="destructive">{t('users.inactive')}</Badge>{/if}
						</p>
						<div class="flex flex-wrap gap-1">
							{#each one.roles as assignment (assignment.role + assignment.server)}
								<Badge variant="secondary">{describe(assignment)}</Badge>
							{:else}
								<span class="text-xs text-muted-foreground">{t('users.no_roles')}</span>
							{/each}
						</div>
						<p class="text-xs text-muted-foreground">
							{one.last_login_at
								? t('users.last_login', { time: ago(one.last_login_at, clock.now) })
								: t('users.never')}
						</p>
					</div>
					<Button
						variant="ghost"
						size="icon"
						title={t('users.edit', { name: one.username })}
						aria-label={t('users.edit', { name: one.username })}
						onclick={() => (account = { value: one })}
					>
						<Pencil />
					</Button>
					<Button
						variant="ghost"
						size="icon"
						disabled={one.id === session.user?.id}
						title={t('users.delete_one', { name: one.username })}
						aria-label={t('users.delete_one', { name: one.username })}
						onclick={() => removeAccount(one)}
					>
						<Trash2 />
					</Button>
				</li>
			{/each}
		</ul>
	</Section>

	{#if invitations.length > 0}
		<Section icon={Mail} title={t('invite.pending')} text={t('invite.pending_text')}>
			<ul class="divide-y rounded-lg border">
				{#each invitations as one (one.id)}
					<li class="flex items-center gap-3 p-3">
						<div class="min-w-0 flex-1 space-y-1">
							<div class="flex flex-wrap gap-1">
								{#each one.roles as assignment (assignment.role + assignment.server)}
									<Badge variant="secondary">{describe(assignment)}</Badge>
								{:else}
									<span class="text-xs text-muted-foreground">{t('users.no_roles')}</span>
								{/each}
							</div>
							<p class="text-xs text-muted-foreground">
								{t('invite.by', {
									name: one.by,
									time: duration(one.expires_at - clock.now)
								})}
							</p>
						</div>
						<Button
							variant="ghost"
							size="icon"
							title={t('invite.delete')}
							aria-label={t('invite.delete')}
							onclick={() => removeInvitation(one)}
						>
							<Trash2 />
						</Button>
					</li>
				{/each}
			</ul>
		</Section>
	{/if}

	<Section icon={ShieldCheck} title={t('roles.title')} text={t('roles.text')}>
		{#snippet actions()}
			<Button variant="outline" size="sm" onclick={() => (role = { value: null })}>
				<Plus />{t('roles.new')}
			</Button>
		{/snippet}
		<ul class="divide-y rounded-lg border">
			{#each roles as one (one.id)}
				<li class="flex items-center gap-3 p-3">
					<div class="min-w-0 flex-1">
						<p class="font-medium">{roleName(one)}</p>
						<p class="text-xs text-muted-foreground">
							{one.id === 'admin'
								? t('roles.everything')
								: t('roles.count', { count: one.permissions.length, total: permissions.length })}
							· {t('roles.holders', { count: holders(one.id) })}
						</p>
					</div>
					{#if one.id !== 'admin'}
						<Button
							variant="ghost"
							size="icon"
							title={t('users.edit', { name: roleName(one) })}
							aria-label={t('users.edit', { name: roleName(one) })}
							onclick={() => (role = { value: one })}
						>
							<Pencil />
						</Button>
					{/if}
					{#if !one.builtin}
						<Button
							variant="ghost"
							size="icon"
							title={t('users.delete_one', { name: one.name })}
							aria-label={t('users.delete_one', { name: one.name })}
							onclick={() => removeRole(one)}
						>
							<Trash2 />
						</Button>
					{/if}
				</li>
			{/each}
		</ul>
	</Section>
</Page>

{#if account}
	<UserDialog account={account.value} {roles} onclose={() => (account = null)} onsaved={saved} />
{/if}
{#if inviting}
	<InviteDialog {roles} onclose={() => (inviting = false)} onmade={load} />
{/if}
{#if role}
	<RoleDialog role={role.value} {permissions} onclose={() => (role = null)} onsaved={saved} />
{/if}
