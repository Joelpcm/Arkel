<!-- What the panel says in the chat when a player comes in. -->
<script lang="ts">
	import { CopyPlus, DoorOpen, MessageSquareText } from '@lucide/svelte';
	import { api } from '$lib/api/client';
	import type { Greeting, Server } from '$lib/api/types';
	import { can, session } from '$lib/auth.svelte';
	import Pick from '$lib/components/pick.svelte';
	import SaveBar from '$lib/components/save-bar.svelte';
	import Section from '$lib/components/section.svelte';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import { Button } from '$lib/components/ui/button';
	import { Label } from '$lib/components/ui/label';
	import { Textarea } from '$lib/components/ui/textarea';
	import { confirm } from '$lib/confirm.svelte';
	import { BLANKS, EXAMPLES, SAMPLE_RATES, fill, inGame, lines } from '$lib/greetings';
	import { language, t } from '$lib/i18n';
	import { attempt, live, mapName } from '$lib/live.svelte';

	let { server }: { server: Server } = $props();
	/** Only this: the rest of the server changes all the time. */
	let id = $derived(server.id);

	const BOXES = ['first', 'known'] as const;
	const NAMES = ['player', 'server', 'map', 'online', 'restart', 'rates'] as const;
	const DELAYS = [5, 10, 20, 45, 90];
	const MOST = { lines: 8, letters: 200 };

	interface Draft {
		enabled: boolean;
		first: string;
		known: string;
		daily: boolean;
		delay: number;
	}
	let saved = $state.raw<Draft | null>(null);
	let draft = $state<Draft | null>(null);
	let boxes = $state<Record<(typeof BOXES)[number], HTMLTextAreaElement | null>>({
		first: null,
		known: null
	});
	let trying = $state(false);

	let allowed = $derived(can('console.command', server.id));
	let dirty = $derived(JSON.stringify(draft) !== JSON.stringify(saved));
	let others = $derived(
		live.servers.filter((other) => other.id !== server.id && can('console.command', other.id))
	);
	let empty = $derived(!draft || lines(draft.first + '\n' + draft.known).length === 0);
	let sample = $derived([
		session.user?.username ?? '',
		server.name,
		mapName(server.map),
		String(Math.max(1, server.players.length)),
		'3 h 20 min',
		SAMPLE_RATES[language.current]
	]);

	const open = ({ enabled, new: first, known, daily, delay }: Greeting): Draft => ({
		enabled,
		first: first.join('\n'),
		known: known.join('\n'),
		daily,
		delay
	});
	const body = ({ enabled, first, known, daily, delay }: Draft): Greeting => ({
		enabled,
		new: lines(first),
		known: lines(known),
		daily,
		delay
	});
	const path = (other = id) => `/servers/${other}/welcome`;

	$effect(() => {
		void attempt(async () => {
			saved = open(await api.get<Greeting>(path()));
			draft = { ...saved };
		});
	});

	async function save() {
		await attempt(async () => {
			saved = open(await api.put<Greeting>(path(), body(draft!)));
			draft = { ...saved };
		}, t('common.saved'));
	}
	async function saveAll() {
		const yes = await confirm({
			title: t('greeting.all'),
			text: t('greeting.all_text', {
				names: new Intl.ListFormat(language.current).format(others.map((other) => other.name))
			}),
			action: t('greeting.all')
		});
		if (!yes) return;
		await attempt(async () => {
			for (const other of others) await api.put(path(other.id), body(saved!));
		}, t('common.saved'));
	}
	async function tryIt() {
		trying = true;
		await attempt(() => api.post(path(), body(draft!)), t('greeting.tried'));
		trying = false;
	}

	/** Where the cursor was. */
	function insert(box: (typeof BOXES)[number], blank: string) {
		const field = boxes[box];
		if (!field || !draft) return;
		field.focus();
		field.setRangeText(blank, field.selectionStart, field.selectionEnd, 'end');
		draft[box] = field.value;
	}
	function start(index: string) {
		const example = EXAMPLES[Number(index)][language.current];
		Object.assign(draft!, {
			enabled: true,
			first: example.first.join('\n'),
			known: example.known.join('\n')
		});
	}
	function wrong(text: string): string {
		const all = lines(text);
		if (all.length > MOST.lines) return t('greeting.too_many', { count: MOST.lines });
		if (all.some((line) => line.length > MOST.letters))
			return t('greeting.too_long', { count: MOST.letters });
		return '';
	}
</script>

{#if draft}
	{@const off = !allowed}
	<Section icon={DoorOpen} title={t('greeting.title')} text={t('greeting.text')}>
		<div class="space-y-6">
			<div class="grid gap-3 lg:grid-cols-2">
				<ToggleRow
					label={t('greeting.enabled')}
					help={t('greeting.enabled_help')}
					bind:checked={draft.enabled}
					disabled={off}
				/>
				{#if allowed}
					<div class="flex items-center justify-between gap-4 rounded-lg border p-4">
						<span class="text-sm font-medium">{t('greeting.example')}</span>
						<Pick
							class="w-52 max-w-[60%]"
							label={t('greeting.example')}
							placeholder={t('greeting.choose')}
							bind:value={() => '', start}
							options={EXAMPLES.map((example, index) => ({
								value: String(index),
								label: example[language.current].name
							}))}
						/>
					</div>
				{/if}
			</div>

			{#each BOXES as box (box)}
				{@const error = wrong(draft[box])}
				<div class="grid gap-x-6 gap-y-3 lg:grid-cols-2">
					<div class="space-y-2">
						<Label for="greeting-{box}">{t(`greeting.${box}`)}</Label>
						<Textarea
							id="greeting-{box}"
							bind:ref={boxes[box]}
							bind:value={draft[box]}
							rows={box === 'first' ? 5 : 3}
							disabled={off}
							aria-invalid={Boolean(error)}
							aria-describedby="greeting-{box}-help"
						/>
						{#if allowed}
							<div class="flex flex-wrap gap-1.5" role="group" aria-label={t('greeting.insert')}>
								{#each NAMES as name, index (name)}
									<Button
										size="sm"
										variant="outline"
										class="h-7 px-2 text-xs"
										title={t(`greeting.blank.${name}_help`)}
										onclick={() => insert(box, BLANKS[language.current][index])}
									>
										+ {t(`greeting.blank.${name}`)}
									</Button>
								{/each}
							</div>
						{/if}
						<p
							id="greeting-{box}-help"
							class="text-xs {error ? 'text-destructive' : 'text-muted-foreground'}"
						>
							{error || t(`greeting.${box}_help`)}
						</p>
					</div>
					<div class="min-w-0 space-y-2">
						<p class="text-sm font-medium text-muted-foreground">{t('greeting.preview')}</p>
						<ul class="space-y-1 rounded-lg bg-muted/40 p-3">
							{#each lines(draft[box]) as line, index (index)}
								<li
									class="w-fit max-w-full rounded-2xl rounded-bl-md bg-teal-600 px-3 py-1.5 text-sm break-words text-white dark:bg-teal-700"
								>
									{inGame(fill(line, sample))}
								</li>
							{:else}
								<li class="py-2 text-sm text-muted-foreground">
									{box === 'first' && lines(draft.known).length > 0
										? t('greeting.same')
										: t('greeting.silent')}
								</li>
							{/each}
						</ul>
					</div>
				</div>
			{/each}

			<div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
				<div class="space-y-2">
					<Label for="greeting-daily">{t('greeting.often')}</Label>
					<Pick
						id="greeting-daily"
						disabled={off}
						bind:value={() => String(draft!.daily), (value) => (draft!.daily = value === 'true')}
						options={[
							{ value: 'true', label: t('greeting.daily') },
							{ value: 'false', label: t('greeting.always') }
						]}
					/>
				</div>
				<div class="space-y-2">
					<Label for="greeting-delay">{t('greeting.delay')}</Label>
					<Pick
						id="greeting-delay"
						disabled={off}
						bind:value={() => String(draft!.delay), (value) => (draft!.delay = Number(value))}
						options={[...new Set([...DELAYS, draft.delay])]
							.sort((a, b) => a - b)
							.map((delay) => ({
								value: String(delay),
								label: t('greeting.seconds', { count: delay })
							}))}
					/>
				</div>
				{#if allowed}
					<div class="flex flex-wrap items-end gap-2 sm:col-span-2 lg:justify-end">
						<Button
							variant="outline"
							disabled={trying || empty || server.phase !== 'running'}
							title={server.phase === 'running' ? undefined : t('chat.stopped')}
							onclick={tryIt}
						>
							<MessageSquareText />{t('greeting.try')}
						</Button>
						{#if others.length > 0}
							<Button variant="outline" disabled={dirty || empty} onclick={saveAll}>
								<CopyPlus />{t('greeting.all')}
							</Button>
						{/if}
					</div>
				{/if}
			</div>
			<p class="text-xs text-muted-foreground">{t('greeting.delay_help')}</p>
		</div>
	</Section>
	<SaveBar {dirty} onsave={save} ondiscard={() => (draft = { ...saved! })} />
{/if}
