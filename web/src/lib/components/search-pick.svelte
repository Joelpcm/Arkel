<!-- Choose from a long list by typing part of a name. -->
<script lang="ts" module>
	export interface Choice {
		value: string;
		/** When two could have the same value. */
		key?: string;
		label: string;
		/** Smaller, under the name. */
		detail?: string;
		/** Beside the name, such as "online". */
		mark?: string;
		/** Shown but not chosen, with the reason in `detail`. */
		disabled?: boolean;
	}
</script>

<script lang="ts">
	import { ChevronsUpDown } from '@lucide/svelte';
	import { plain } from '$lib/classes';
	import { Button } from '$lib/components/ui/button';
	import * as Command from '$lib/components/ui/command';
	import * as Popover from '$lib/components/ui/popover';
	import { t } from '$lib/i18n';

	let {
		value = '',
		choices,
		title,
		id,
		disabled = false,
		invalid = false,
		placeholder,
		describedby,
		own,
		onpick
	}: {
		value?: string;
		choices: Choice[];
		/** For screen readers, and when nothing is chosen. */
		title: string;
		id?: string;
		disabled?: boolean;
		invalid?: boolean;
		/** Shown when nothing is chosen. */
		placeholder?: string;
		/** Id of the text that explains what is wrong. */
		describedby?: string;
		/** What is written, when it is good to use as it is. */
		own?: (query: string) => string | null;
		onpick: (value: string) => void;
	} = $props();

	const MOST = 80;
	let open = $state(false);
	let query = $state('');
	let found = $derived.by(() => {
		const words = plain(query).split(/\s+/).filter(Boolean);
		return choices.filter((choice) => {
			const text = plain(`${choice.label} ${choice.detail ?? ''} ${choice.value}`);
			return words.every((word) => text.includes(word));
		});
	});
	let written = $derived(own?.(query.trim()) ?? null);
	let chosen = $derived(choices.find((choice) => choice.value === value));

	function pick(next: string) {
		open = false;
		query = '';
		onpick(next);
	}
</script>

<Popover.Root bind:open>
	<Popover.Trigger {disabled}>
		{#snippet child({ props })}
			<Button
				variant="outline"
				{disabled}
				aria-label={value ? `${title}: ${chosen?.label ?? value}` : title}
				aria-invalid={invalid || undefined}
				aria-describedby={describedby}
				{...props}
				class="w-full justify-between font-normal"
				{id}
			>
				<span class="truncate {value ? '' : 'text-muted-foreground'}">
					{value ? (chosen?.label ?? value) : (placeholder ?? t('commands.choose'))}
				</span>
				<ChevronsUpDown class="text-muted-foreground" />
			</Button>
		{/snippet}
	</Popover.Trigger>
	<Popover.Content class="w-(--bits-popover-anchor-width) min-w-72 p-0" align="start">
		<Command.Root shouldFilter={false}>
			<Command.Input bind:value={query} placeholder={t('commands.find')} />
			<Command.List>
				{#if written && !found.some((choice) => choice.value === written)}
					<Command.Item value={`own:${written}`} onSelect={() => pick(written)}>
						{t('commands.use', { value: written })}
					</Command.Item>
				{/if}
				{#each found.slice(0, MOST) as choice (choice.key ?? choice.value)}
					<Command.Item
						value={choice.key ?? choice.value}
						disabled={choice.disabled}
						onSelect={() => pick(choice.value)}
					>
						<span class="min-w-0 flex-1">
							<span class="block truncate">{choice.label}</span>
							{#if choice.detail}
								<span class="block truncate text-[11px] text-muted-foreground">
									{choice.detail}
								</span>
							{/if}
						</span>
						{#if choice.mark}
							<span class="shrink-0 text-xs text-green-600 dark:text-green-400">
								{choice.mark}
							</span>
						{/if}
					</Command.Item>
				{/each}
				{#if found.length > MOST}
					<p class="p-3 text-center text-xs text-muted-foreground">
						{t('rules.more_found', { count: found.length - MOST })}
					</p>
				{:else if found.length === 0 && !written}
					<p class="p-3 text-center text-xs text-muted-foreground">{t('commands.nothing')}</p>
				{/if}
			</Command.List>
		</Command.Root>
	</Popover.Content>
</Popover.Root>
