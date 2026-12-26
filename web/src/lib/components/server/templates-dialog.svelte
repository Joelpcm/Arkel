<!-- Settings saved with a name: use them here or save the ones of this server. -->
<script lang="ts">
	import { Save, Trash2 } from '@lucide/svelte';
	import { onMount } from 'svelte';
	import { api } from '$lib/api/client';
	import type { GameClasses, Template, TemplatePart } from '$lib/api/types';
	import { can, session } from '$lib/auth.svelte';
	import Field from '$lib/components/field.svelte';
	import { Badge } from '$lib/components/ui/badge';
	import { Button } from '$lib/components/ui/button';
	import { Checkbox } from '$lib/components/ui/checkbox';
	import * as Dialog from '$lib/components/ui/dialog';
	import { Input } from '$lib/components/ui/input';
	import { confirm } from '$lib/confirm.svelte';
	import { t } from '$lib/i18n';
	import { attempt } from '$lib/live.svelte';
	import { filled, READY, take, use, type ReadyName, type State } from '$lib/templates';

	let {
		current,
		part,
		classes,
		onapply,
		onclose
	}: {
		current: State;
		/** The view it was opened from. */
		part: TemplatePart;
		classes: GameClasses;
		onapply: (next: State) => void;
		onclose: () => void;
	} = $props();

	const NAMES = Object.keys(READY) as ReadyName[];
	let saved = $state.raw<Template[] | null>(null);
	let name = $state('');
	let some = $derived(filled(current));
	// svelte-ignore state_referenced_locally
	let chosen = $state<TemplatePart[]>(filled(current).filter((other) => other === part));

	const load = () => attempt(async () => (saved = await api.get<Template[]>('/templates')));
	onMount(() => void load());

	async function save(event: SubmitEvent) {
		event.preventDefault();
		const { values, rules } = take(current, chosen);
		const body = { name, parts: chosen, settings: values, rules };
		if (await attempt(() => api.post('/templates', body), t('common.saved'))) {
			name = '';
			await load();
		}
	}

	async function remove(template: Template) {
		const yes = await confirm({
			title: t('templates.delete_title', { name: template.name }),
			text: t('templates.delete_text'),
			action: t('templates.delete'),
			danger: true
		});
		if (yes && (await attempt(() => api.delete(`/templates/${template.id}`)))) await load();
	}

	const apply = (template: Template) =>
		onapply(use(current, { values: template.settings, rules: template.rules }, template.parts));
	const choose = (other: TemplatePart, on: boolean) =>
		(chosen = on ? [...chosen, other] : chosen.filter((known) => known !== other));
</script>

<Dialog.Root open onOpenChange={(open) => !open && onclose()}>
	<Dialog.Content class="max-h-[90dvh] overflow-y-auto sm:max-w-2xl">
		<Dialog.Header>
			<Dialog.Title>{t('templates.title')}</Dialog.Title>
			<Dialog.Description>{t('templates.text')}</Dialog.Description>
		</Dialog.Header>

		<section class="space-y-1">
			<h3 class="text-sm font-medium">{t('templates.mine')}</h3>
			<ul class="divide-y">
				{#each saved ?? [] as template (template.id)}
					<li class="flex flex-wrap items-center gap-x-3 gap-y-2 py-3">
						<div class="min-w-0 flex-1 basis-48 space-y-1">
							<p class="truncate text-sm font-medium">{template.name}</p>
							<p class="flex flex-wrap items-center gap-1 text-xs text-muted-foreground">
								{#each template.parts as other (other)}
									<Badge variant="secondary">{t(`config.${other}`)}</Badge>
								{/each}
								{t('templates.by', { name: template.author })}
							</p>
						</div>
						<Button variant="outline" size="sm" onclick={() => apply(template)}>
							{t('templates.use')}
						</Button>
						{#if template.author === session.user?.username || can('settings.manage')}
							<Button
								variant="ghost"
								size="icon"
								title={t('templates.delete')}
								aria-label="{t('templates.delete')}: {template.name}"
								onclick={() => remove(template)}
							>
								<Trash2 />
							</Button>
						{/if}
					</li>
				{:else}
					<li class="py-3 text-sm text-muted-foreground">{saved ? t('templates.none') : '…'}</li>
				{/each}
			</ul>
		</section>

		<section class="space-y-1">
			<h3 class="text-sm font-medium">{t('templates.ready')}</h3>
			<ul class="divide-y">
				{#each NAMES as ready (ready)}
					<li class="flex items-center gap-3 py-3">
						<div class="min-w-0 flex-1">
							<p class="text-sm font-medium">{t(`templates.${ready}`)}</p>
							<p class="text-xs text-muted-foreground">{t(`templates.${ready}_text`)}</p>
						</div>
						<Button
							variant="outline"
							size="sm"
							aria-label="{t('templates.use')}: {t(`templates.${ready}`)}"
							onclick={() => onapply(READY[ready].add(current, classes))}
						>
							{t('templates.use')}
						</Button>
					</li>
				{/each}
			</ul>
		</section>

		<form class="space-y-4 rounded-lg border bg-muted/20 p-4" onsubmit={save}>
			<h3 class="text-sm font-medium">{t('templates.save')}</h3>
			{#if some.length === 0}
				<p class="text-sm text-muted-foreground">{t('templates.nothing')}</p>
			{:else}
				<Field id="template-name" label={t('templates.name')}>
					<Input id="template-name" bind:value={name} maxlength={60} required />
				</Field>
				<div class="flex flex-wrap gap-x-5 gap-y-3" role="group" aria-label={t('templates.parts')}>
					{#each some as other (other)}
						<label class="flex items-center gap-2 text-sm">
							<Checkbox
								checked={chosen.includes(other)}
								onCheckedChange={(on) => choose(other, on === true)}
							/>
							{t(`config.${other}`)}
						</label>
					{/each}
				</div>
				<Button type="submit" disabled={chosen.length === 0}><Save />{t('common.save')}</Button>
			{/if}
		</form>
	</Dialog.Content>
</Dialog.Root>
