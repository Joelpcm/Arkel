<script lang="ts">
	import { CircleUser } from '@lucide/svelte';
	import { toast } from 'svelte-sonner';
	import * as Card from '$lib/components/ui/card';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import Field from '$lib/components/field.svelte';
	import Page from '$lib/components/page.svelte';
	import PageHeader from '$lib/components/page-header.svelte';
	import { api } from '$lib/api/client';
	import { signedIn, type User } from '$lib/auth.svelte';
	import { language, t, type Language } from '$lib/i18n';

	let current = $state('');
	let password = $state('');
	let busy = $state(false);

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
	</div>
</Page>
