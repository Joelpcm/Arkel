<!-- What the panel answers when a player writes `!word` in the chat. -->
<script lang="ts">
	import { MessageSquareReply, Plus, Save, Trash2 } from '@lucide/svelte';
	import { api } from '$lib/api/client';
	import type { Replies, Server } from '$lib/api/types';
	import { can } from '$lib/auth.svelte';
	import Pick from '$lib/components/pick.svelte';
	import Section from '$lib/components/section.svelte';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import { Label } from '$lib/components/ui/label';
	import { Textarea } from '$lib/components/ui/textarea';
	import { BLANKS, inGame, lines } from '$lib/greetings';
	import { language, t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';
	import { EXAMPLES, MOST, problem, word, type Answer } from '$lib/replies';

	let { server }: { server: Server } = $props();
	/** Only this: the rest of the server changes all the time. */
	let id = $derived(server.id);

	const SHARES = [25, 50, 67, 75, 100];
	/** The time is said where whoever saves it is. */
	const zone = Intl.DateTimeFormat().resolvedOptions().timeZone;

	interface Draft {
		enabled: boolean;
		answers: Answer[];
		votes: boolean;
		share: number;
	}
	let saved = $state.raw<Draft | null>(null);
	let draft = $state<Draft | null>(null);
	let saving = $state(false);

	let allowed = $derived(can('console.command', server.id));
	let dirty = $derived(JSON.stringify(draft) !== JSON.stringify(saved));
	let problems = $derived(draft?.answers.map((answer) => problem(answer, draft!.answers)) ?? []);
	let wrong = $derived(problems.some(Boolean));
	let builtIn = $derived(
		language.current === 'es'
			? ['ayuda', 'hora', ...(draft?.votes ? ['dia', 'noche'] : [])]
			: ['help', 'time', ...(draft?.votes ? ['day', 'night'] : [])]
	);

	const open = (replies: Replies): Draft => ({
		enabled: replies.enabled,
		answers: replies.answers.map((answer) => ({
			word: answer.word,
			text: answer.lines.join('\n')
		})),
		votes: replies.votes,
		share: replies.share
	});
	const path = () => `/servers/${id}/replies`;

	$effect(() => {
		void attempt(async () => {
			const read = await api.get<Replies>(path());
			saved = open(read);
			draft = structuredClone(saved);
		});
	});

	async function save() {
		saving = true;
		await attempt(async () => {
			const body: Replies = {
				enabled: draft!.enabled,
				answers: draft!.answers.map((answer) => ({
					word: word(answer.word),
					lines: lines(answer.text)
				})),
				votes: draft!.votes,
				share: draft!.share,
				timezone: zone
			};
			const read = await api.put<Replies>(path(), body);
			saved = open(read);
			draft = structuredClone(saved);
		}, t('common.saved'));
		saving = false;
	}

	function add(index: string) {
		const example = EXAMPLES[Number(index)];
		draft!.answers.push(
			example
				? { word: example.word, text: example.text[language.current].join('\n') }
				: { word: '', text: '' }
		);
	}
</script>

{#if draft}
	{@const off = !allowed}
	<Section
		icon={MessageSquareReply}
		title={t('replies.title')}
		text={t('replies.text', {
			restart: BLANKS[language.current][4],
			player: BLANKS[language.current][0],
			rates: BLANKS[language.current][5]
		})}
	>
		<div class="space-y-6">
			<div class="grid gap-3 lg:grid-cols-2">
				<ToggleRow
					label={t('replies.enabled')}
					help={t('replies.enabled_help')}
					bind:checked={draft.enabled}
					disabled={off}
				/>
				<ToggleRow
					label={t('replies.votes')}
					help={t('replies.votes_help')}
					bind:checked={draft.votes}
					disabled={off}
				/>
			</div>

			<div class="grid gap-4 sm:grid-cols-2">
				<div class="space-y-2">
					<Label for="replies-share">{t('replies.share')}</Label>
					<Pick
						id="replies-share"
						disabled={off || !draft.votes}
						bind:value={() => String(draft!.share), (value) => (draft!.share = Number(value))}
						options={[...new Set([...SHARES, draft.share])]
							.sort((a, b) => a - b)
							.map((share) => ({
								value: String(share),
								label:
									share === 100 ? t('replies.everybody') : t('replies.percent', { count: share })
							}))}
					/>
				</div>
				<div class="space-y-2">
					<p class="text-sm font-medium">{t('replies.own')}</p>
					<ul class="space-y-1 text-sm text-muted-foreground">
						{#each builtIn as name (name)}
							<li>
								<code class="font-mono text-foreground">!{name}</code>
								— {t(`replies.own.${name}` as 'replies.own.ayuda')}
							</li>
						{/each}
					</ul>
				</div>
			</div>
			<p class="text-xs text-muted-foreground">
				{t('replies.zone', { zone: zone.replace('_', ' ') })}
			</p>

			<div class="space-y-3">
				<p class="text-sm font-medium">{t('replies.answers')}</p>
				{#each draft.answers as answer, index (index)}
					{@const error = problems[index]}
					<div class="grid gap-3 rounded-lg border p-3 sm:grid-cols-[12rem_1fr_auto]">
						<div class="space-y-1">
							<Label for="reply-word-{index}" class="text-xs">{t('replies.word')}</Label>
							<div class="relative">
								<span
									class="absolute top-1/2 left-3 -translate-y-1/2 font-mono text-muted-foreground"
								>
									!
								</span>
								<Input
									id="reply-word-{index}"
									class="pl-6 font-mono"
									bind:value={answer.word}
									maxlength={20}
									disabled={off}
									autocomplete="off"
									aria-invalid={error === 'word' || error === 'own' || error === 'repeated'}
								/>
							</div>
						</div>
						<div class="min-w-0 space-y-1">
							<Label for="reply-text-{index}" class="text-xs">{t('replies.lines')}</Label>
							<Textarea
								id="reply-text-{index}"
								bind:value={answer.text}
								rows={Math.min(4, Math.max(2, lines(answer.text).length))}
								disabled={off}
								aria-invalid={Boolean(error) && error !== 'word'}
								aria-describedby="reply-help-{index}"
							/>
							<p
								id="reply-help-{index}"
								class="text-xs {error ? 'text-destructive' : 'text-muted-foreground'}"
							>
								{#if error}
									{t(`replies.problem.${error}`, { lines: MOST.lines, letters: MOST.letters })}
								{:else}
									{t('replies.says')}
									{inGame(lines(answer.text).join(' / '))}
								{/if}
							</p>
						</div>
						{#if allowed}
							<Button
								variant="ghost"
								size="icon"
								class="self-start sm:mt-5"
								aria-label={t('replies.remove', { word: answer.word || '…' })}
								onclick={() => draft!.answers.splice(index, 1)}
							>
								<Trash2 />
							</Button>
						{/if}
					</div>
				{:else}
					<p class="rounded-lg border border-dashed p-4 text-center text-sm text-muted-foreground">
						{t('replies.none')}
					</p>
				{/each}
				{#if allowed && draft.answers.length < MOST.answers}
					<div class="flex flex-wrap items-center gap-2">
						<Button variant="outline" onclick={() => add('')}><Plus />{t('replies.add')}</Button>
						<Pick
							class="w-56"
							label={t('replies.example')}
							placeholder={t('replies.example')}
							bind:value={() => '', add}
							options={EXAMPLES.filter(
								(example) => !draft!.answers.some((answer) => word(answer.word) === example.word)
							).map((example) => ({
								value: String(EXAMPLES.indexOf(example)),
								label: `!${example.word}`
							}))}
						/>
					</div>
				{/if}
			</div>

			{#if allowed}
				<div class="flex justify-end">
					<Button disabled={!dirty || wrong || saving} onclick={save}>
						<Save />{t('replies.save')}
					</Button>
				</div>
			{/if}
		</div>
	</Section>
{/if}
