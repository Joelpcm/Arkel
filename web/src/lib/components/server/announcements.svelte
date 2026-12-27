<!-- Messages the panel says in turn in the chat while somebody is playing. -->
<script lang="ts">
	import { Megaphone, MessageSquareText, Plus, Save, Trash2 } from '@lucide/svelte';
	import { api } from '$lib/api/client';
	import type { Announcements, Server } from '$lib/api/types';
	import { EVERY, EXAMPLES, MOST, problem } from '$lib/announcements';
	import { can, session } from '$lib/auth.svelte';
	import Pick from '$lib/components/pick.svelte';
	import Section from '$lib/components/section.svelte';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import { Label } from '$lib/components/ui/label';
	import { BLANKS, SAMPLE_RATES, fill, inGame } from '$lib/greetings';
	import { language, t } from '$lib/i18n';
	import { attempt, mapName } from '$lib/live.svelte';

	let { server }: { server: Server } = $props();
	/** Only this: the rest of the server changes all the time. */
	let id = $derived(server.id);

	/** Of the blanks of the welcome, all but the player, in the same order. */
	const NAMES = ['server', 'map', 'online', 'restart', 'rates'] as const;

	let saved = $state.raw<Announcements | null>(null);
	let draft = $state<Announcements | null>(null);
	let saving = $state(false);
	let trying = $state<number | null>(null);
	/** Where the blanks go: the last field used. */
	let last = $state(0);
	let field: HTMLInputElement | null = null;

	let allowed = $derived(can('console.command', server.id));
	let dirty = $derived(JSON.stringify(draft) !== JSON.stringify(saved));
	let problems = $derived(draft?.messages.map(problem) ?? []);
	let wrong = $derived(problems.some(Boolean));
	let sample = $derived([
		session.user?.username ?? '',
		server.name,
		mapName(server.map),
		String(Math.max(1, server.players.length)),
		'3 h 20 min',
		SAMPLE_RATES[language.current]
	]);
	let blanks = $derived(BLANKS[language.current]);
	const path = () => `/servers/${id}/announcements`;

	function every(count: number): string {
		if (count === 60) return t('announce.hour');
		if (count > 60 && count % 60 === 0) return t('announce.hours', { count: count / 60 });
		return t('announce.minutes', { count });
	}

	$effect(() => {
		void attempt(async () => {
			saved = await api.get<Announcements>(path());
			draft = structuredClone(saved);
		});
	});

	async function save() {
		saving = true;
		await attempt(async () => {
			saved = await api.put<Announcements>(path(), {
				...draft!,
				messages: draft!.messages.map((text) => text.trim()).filter(Boolean)
			});
			draft = structuredClone(saved);
		}, t('common.saved'));
		saving = false;
	}

	async function tryIt(index: number) {
		trying = index;
		await attempt(
			() => api.post(path(), { text: draft!.messages[index], big: draft!.big }),
			t('announce.tried')
		);
		trying = null;
	}

	function add(text = '') {
		draft!.messages.push(text);
		last = draft!.messages.length - 1;
		field = null;
	}

	/** Where the cursor was, in the last field used. */
	function insert(blank: string) {
		if (!draft) return;
		if (draft.messages.length === 0) add();
		const index = Math.min(last, draft.messages.length - 1);
		if (!field || !field.isConnected || index !== last) {
			draft.messages[index] += blank;
			return;
		}
		field.focus();
		field.setRangeText(blank, field.selectionStart ?? 0, field.selectionEnd ?? 0, 'end');
		draft.messages[index] = field.value;
	}
</script>

{#if draft}
	{@const off = !allowed}
	<Section icon={Megaphone} title={t('announce.title')} text={t('announce.text')}>
		<div class="space-y-6">
			<div class="grid gap-3 lg:grid-cols-2">
				<ToggleRow
					label={t('announce.enabled')}
					help={t('announce.enabled_help')}
					bind:checked={draft.enabled}
					disabled={off}
				/>
				<ToggleRow
					label={t('announce.big')}
					help={t('announce.big_help')}
					bind:checked={draft.big}
					disabled={off}
				/>
			</div>

			<div class="max-w-sm space-y-2">
				<Label for="announce-every">{t('announce.every')}</Label>
				<Pick
					id="announce-every"
					disabled={off}
					bind:value={() => String(draft!.every), (value) => (draft!.every = Number(value))}
					options={[...new Set([...EVERY, draft.every])]
						.sort((a, b) => a - b)
						.map((count) => ({ value: String(count), label: every(count) }))}
				/>
				<p class="text-xs text-muted-foreground">{t('announce.every_help')}</p>
			</div>

			<div class="space-y-3">
				<p class="text-sm font-medium">{t('announce.messages')}</p>
				{#each draft.messages as _, index (index)}
					{@const error = problems[index]}
					<div class="flex items-start gap-2 rounded-lg border p-3">
						<span
							class="mt-2 w-5 shrink-0 text-right text-sm text-muted-foreground tabular-nums"
							aria-hidden="true"
						>
							{index + 1}
						</span>
						<div class="min-w-0 flex-1 space-y-1">
							<Input
								bind:value={draft.messages[index]}
								onfocus={(event) => {
									last = index;
									field = event.currentTarget;
								}}
								maxlength={MOST.letters + 20}
								disabled={off}
								autocomplete="off"
								aria-label={t('announce.message', { count: index + 1 })}
								aria-invalid={Boolean(error)}
								aria-describedby="announce-help-{index}"
							/>
							<p
								id="announce-help-{index}"
								class="text-xs break-words {error ? 'text-destructive' : 'text-muted-foreground'}"
							>
								{#if error === 'long'}
									{t('announce.too_long', { count: MOST.letters })}
								{:else if error === 'player'}
									{t('announce.player', { blank: blanks[0] })}
								{:else}
									{t('announce.says')}
									{inGame(fill(draft.messages[index].trim(), sample))}
								{/if}
							</p>
						</div>
						{#if allowed}
							<Button
								variant="ghost"
								size="icon"
								title={t('announce.try_help')}
								aria-label={`${t('announce.try')}: ${t('announce.message', { count: index + 1 })}`}
								disabled={trying !== null ||
									Boolean(error) ||
									!draft.messages[index].trim() ||
									server.phase !== 'running'}
								onclick={() => tryIt(index)}
							>
								<MessageSquareText />
							</Button>
							<Button
								variant="ghost"
								size="icon"
								aria-label={t('announce.remove', { count: index + 1 })}
								onclick={() => draft!.messages.splice(index, 1)}
							>
								<Trash2 />
							</Button>
						{/if}
					</div>
				{:else}
					<p class="rounded-lg border border-dashed p-4 text-center text-sm text-muted-foreground">
						{t('announce.none')}
					</p>
				{/each}

				{#if allowed}
					<div class="flex flex-wrap gap-1.5" role="group" aria-label={t('greeting.insert')}>
						{#each NAMES as name, index (name)}
							{@const blank = blanks[index + 1]}
							<Button
								size="sm"
								variant="outline"
								class="h-7 px-2 text-xs"
								title={t(`greeting.blank.${name}_help`)}
								onclick={() => insert(blank)}
							>
								+ {t(`greeting.blank.${name}`)}
							</Button>
						{/each}
					</div>
					<p class="text-xs text-muted-foreground">
						{t('announce.blanks', {
							blanks: new Intl.ListFormat(language.current).format(blanks.slice(1)),
							restart: blanks[4]
						})}
					</p>
					{#if draft.messages.length < MOST.messages}
						<div class="flex flex-wrap items-center gap-2">
							<Button variant="outline" onclick={() => add()}>
								<Plus />{t('announce.add')}
							</Button>
							<Pick
								class="w-56"
								label={t('announce.example')}
								placeholder={t('announce.example')}
								bind:value={() => '', (index) => add(EXAMPLES[Number(index)][language.current])}
								options={EXAMPLES.filter(
									(example) => !draft!.messages.includes(example[language.current])
								).map((example) => ({
									value: String(EXAMPLES.indexOf(example)),
									label: example[language.current]
								}))}
							/>
						</div>
					{/if}
				{/if}
			</div>

			{#if allowed}
				<div class="flex justify-end">
					<Button disabled={!dirty || wrong || saving} onclick={save}>
						<Save />{t('common.save')}
					</Button>
				</div>
			{/if}
		</div>
	</Section>
{/if}
