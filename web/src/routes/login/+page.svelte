<script lang="ts">
	import { goto } from '$app/navigation';
	import { onMount } from 'svelte';
	import { CircleAlert, LoaderCircle } from '@lucide/svelte';
	import * as Card from '$lib/components/ui/card';
	import * as Alert from '$lib/components/ui/alert';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import Field from '$lib/components/field.svelte';
	import { api, ApiError } from '$lib/api/client';
	import { session, signedIn, type User } from '$lib/auth.svelte';
	import { language, setLanguage, t } from '$lib/i18n';

	let username = $state('');
	let password = $state('');
	let confirm = $state('');
	let code = $state('');
	let error = $state('');
	/** The password was right and the code of the phone is missing. */
	let second = $state(false);
	let busy = $state(false);

	onMount(() => {
		if (session.user) void goto('/');
	});

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		error = '';
		if (session.setupNeeded && password !== confirm) {
			error = t('setup.mismatch');
			return;
		}
		busy = true;
		try {
			const user = session.setupNeeded
				? await api.post<User>('/setup', { code, username, password, language: language.current })
				: await api.post<User>('/auth/login', { username, password, code });
			signedIn(user);
			await goto('/');
		} catch (failure) {
			if ((failure as ApiError).code === 'code_needed') second = true;
			else error = (failure as Error).message;
		} finally {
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
			<Card.Description>
				{session.setupNeeded ? t('setup.title') : t('login.title')}
			</Card.Description>
		</Card.Header>
		<Card.Content>
			<form onsubmit={submit} class="space-y-4">
				{#if error}
					<Alert.Root variant="destructive">
						<CircleAlert /><Alert.Description>{error}</Alert.Description>
					</Alert.Root>
				{/if}
				{#if session.setupNeeded}
					<Field id="code" label={t('setup.code')} help={t('setup.code_help')}>
						<Input id="code" bind:value={code} required autocomplete="off" class="font-mono" />
					</Field>
				{/if}
				{#if second}
					<Field id="second" label={t('login.code')} help={t('login.code_help')}>
						<Input
							id="second"
							bind:value={code}
							required
							autofocus
							autocomplete="one-time-code"
							maxlength={30}
							class="font-mono"
						/>
					</Field>
				{/if}
				<Field id="username" label={t('login.user')}>
					<Input
						id="username"
						bind:value={username}
						required
						autocomplete="username"
						autocapitalize="none"
					/>
				</Field>
				<Field
					id="password"
					label={t('login.password')}
					help={session.setupNeeded ? t('setup.password_help') : undefined}
				>
					<Input
						id="password"
						type="password"
						bind:value={password}
						required
						autocomplete={session.setupNeeded ? 'new-password' : 'current-password'}
					/>
				</Field>
				{#if session.setupNeeded}
					<Field id="confirm" label={t('setup.confirm')}>
						<Input
							id="confirm"
							type="password"
							bind:value={confirm}
							required
							autocomplete="new-password"
						/>
					</Field>
				{/if}
				<Button type="submit" class="w-full" disabled={busy}>
					{#if busy}<LoaderCircle class="animate-spin" />{/if}
					{session.setupNeeded ? t('setup.create') : t('login.enter')}
				</Button>
			</form>
			<div class="mt-6 flex justify-center gap-4 text-xs">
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
