<script lang="ts">
	import { CircleUser, MonitorSmartphone } from '@lucide/svelte';
	import { onMount } from 'svelte';
	import { toast } from 'svelte-sonner';
	import * as Card from '$lib/components/ui/card';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import Field from '$lib/components/field.svelte';
	import Page from '$lib/components/page.svelte';
	import PageHeader from '$lib/components/page-header.svelte';
	import { api } from '$lib/api/client';
	import type { Session } from '$lib/api/types';
	import TwoFactor from '$lib/components/two-factor.svelte';
	import Section from '$lib/components/section.svelte';
	import { browserName } from '$lib/browser';
	import { date } from '$lib/format';
	import { attempt } from '$lib/live.svelte';
	import { signedIn, type User } from '$lib/auth.svelte';
	import { language, t, type Language } from '$lib/i18n';

	let current = $state('');
	let password = $state('');
	let busy = $state(false);
	let sessions = $state<Session[]>([]);

	async function load() {
		await attempt(async () => (sessions = await api.get<Session[]>('/auth/sessions')));
	}
	onMount(() => void load());

	async function close(id: string) {
		await attempt(() => api.delete(`/auth/sessions/${id}`), t('account.closed'));
		await load();
	}

	async function choose(value: Language) {
		try {
			signedIn(await api.patch<User>('/auth/me', { language: value }));
		} catch (error) {
			toast.error((error as Error).message);
		}
	}

	async function change(event: SubmitEvent) {
		event.preventDefault();
		busy = true;
		try {
			await api.patch('/auth/me', { current_password: current, new_password: password });
			current = password = '';
			toast.success(t('account.changed'));
			await load();
		} catch (error) {
			toast.error((error as Error).message);
		} finally {
			busy = false;
		}
	}
</script>

<Page>
	<PageHeader icon={CircleUser} title={t('account.title')} subtitle={t('account.subtitle')} />
	<div class="grid gap-6 lg:grid-cols-2">
		<Card.Root>
			<Card.Header>
				<Card.Title>{t('account.language')}</Card.Title>
				<Card.Description>{t('account.language_help')}</Card.Description>
			</Card.Header>
			<Card.Content class="flex gap-2">
				{#each [['es', 'Español'], ['en', 'English']] as const as [value, name] (value)}
					<Button
						variant={language.current === value ? 'default' : 'outline'}
						onclick={() => choose(value)}
					>
						{name}
					</Button>
				{/each}
			</Card.Content>
		</Card.Root>
		<Card.Root>
			<Card.Header>
				<Card.Title>{t('account.password')}</Card.Title>
				<Card.Description>{t('account.password_help')}</Card.Description>
			</Card.Header>
			<Card.Content>
				<form class="space-y-4" onsubmit={change}>
					<Field id="current" label={t('account.current')}>
						<Input
							id="current"
							type="password"
							required
							autocomplete="current-password"
							bind:value={current}
						/>
					</Field>
					<Field id="new" label={t('account.new')} help={t('setup.password_help')}>
						<Input
							id="new"
							type="password"
							required
							minlength={10}
							autocomplete="new-password"
							bind:value={password}
						/>
					</Field>
					<Button type="submit" disabled={busy}>{t('common.save')}</Button>
				</form>
			</Card.Content>
		</Card.Root>
		<div class="lg:col-span-2"><TwoFactor onchange={load} /></div>
		<div class="lg:col-span-2">
			<Section
				icon={MonitorSmartphone}
				title={t('account.sessions')}
				text={t('account.sessions_help')}
			>
				<ul class="divide-y rounded-lg border">
					{#each sessions as open (open.id)}
						<li class="flex items-center gap-3 p-3">
							<div class="min-w-0 flex-1" title={open.client}>
								<p class="truncate text-sm font-medium">{browserName(open.client)}</p>
								<p class="text-xs text-muted-foreground">
									{t('account.since', { date: date(open.created_at) })}
								</p>
							</div>
							{#if open.current}
								<span class="text-xs text-muted-foreground">{t('account.this_one')}</span>
							{:else}
								<Button variant="outline" size="sm" onclick={() => close(open.id)}>
									{t('account.close')}
								</Button>
							{/if}
						</li>
					{/each}
				</ul>
			</Section>
		</div>
	</div>
</Page>
