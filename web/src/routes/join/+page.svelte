<!-- Where an invitation leads: whoever got it makes their own account. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { CircleAlert, LoaderCircle } from '@lucide/svelte';
	import * as Alert from '$lib/components/ui/alert';
	import * as Card from '$lib/components/ui/card';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import Field from '$lib/components/field.svelte';
	import { api } from '$lib/api/client';
	import { language, setLanguage, t } from '$lib/i18n';

	let token = '';
	let by = $state<string | null>(null);
	let username = $state('');
	let password = $state('');
	let confirm = $state('');
	let error = $state('');
	let busy = $state(true);

	onMount(async () => {
		token = location.hash.slice(1);
		try {
			by = (await api.post<{ by: string }>('/join/look', { token })).by;
		} catch (failure) {
			error = (failure as Error).message;
		}
		busy = false;
	});

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		error = password === confirm ? '' : t('setup.mismatch');
		if (error) return;
		busy = true;
		try {
			await api.post('/join', { token, username, password, language: language.current });
			// Starting again, now with the session. The link is not left in the history.
			location.replace('/');
		} catch (failure) {
			error = (failure as Error).message;
			busy = false;
		}
	}
</script>

<div class="flex min-h-screen items-center justify-center bg-background p-4">
	<Card.Root class="w-full max-w-md">
		<Card.Header class="space-y-1 text-center">
			<div class="mb-2 flex items-center justify-center gap-2">
				<img src="/icon.svg" alt="" class="h-9 w-9" />
				<h1 class="text-2xl font-bold">Arkel</h1>
			</div>
			{#if by !== null}
				<Card.Description>{t('join.title', { name: by })}</Card.Description>
			{/if}
		</Card.Header>
		<Card.Content class="space-y-4">
			{#if error}
				<Alert.Root variant="destructive">
					<CircleAlert /><Alert.Description>{error}</Alert.Description>
				</Alert.Root>
			{/if}
			{#if by !== null}
				<form onsubmit={submit} class="space-y-4">
					<Field id="username" label={t('users.name')} help={t('users.name_help')}>
						<Input
							id="username"
							bind:value={username}
							required
							minlength={3}
							maxlength={32}
							autocomplete="username"
							autocapitalize="none"
						/>
					</Field>
					<Field id="password" label={t('login.password')} help={t('setup.password_help')}>
						<Input
							id="password"
							type="password"
							bind:value={password}
							required
							minlength={10}
							maxlength={256}
							autocomplete="new-password"
						/>
					</Field>
					<Field id="confirm" label={t('setup.confirm')}>
						<Input
							id="confirm"
							type="password"
							bind:value={confirm}
							required
							autocomplete="new-password"
						/>
					</Field>
					<Button type="submit" class="w-full" disabled={busy}>
						{#if busy}<LoaderCircle class="animate-spin" />{/if}
						{t('join.make')}
					</Button>
				</form>
			{:else if !busy}
				<p class="text-center text-sm text-muted-foreground">{t('join.ask')}</p>
				<Button variant="outline" class="w-full" href="/login">{t('join.login')}</Button>
			{/if}
			<div class="flex justify-center gap-4 pt-2 text-xs">
				{#each [['es', 'Español'], ['en', 'English']] as const as [value, name] (value)}
					<button
						type="button"
						class={language.current === value ? 'font-semibold' : 'text-muted-foreground'}
						onclick={() => setLanguage(value)}
					>
						{name}
					</button>
				{/each}
			</div>
		</Card.Content>
	</Card.Root>
</div>
