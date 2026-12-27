<script lang="ts">
	import { Save, Undo2 } from '@lucide/svelte';
	import { beforeNavigate } from '$app/navigation';
	import { Button } from '$lib/components/ui/button';
	import { t } from '$lib/i18n';

	let {
		dirty,
		onsave,
		ondiscard,
		blocked = '',
		keeps = () => false
	}: {
		dirty: boolean;
		/** Why it cannot be saved yet. */
		blocked?: string;
		onsave: () => Promise<unknown>;
		ondiscard: () => void;
		/** Whether what is not saved is still there after going to that address. */
		keeps?: (to: URL) => boolean;
	} = $props();
	let saving = $state(false);

	async function save() {
		saving = true;
		await onsave();
		saving = false;
	}

	beforeNavigate((navigation) => {
		if (navigation.to && keeps(navigation.to.url)) return;
		if (dirty && !window.confirm(t('save.leave'))) navigation.cancel();
	});
</script>

{#if dirty}
	<div
		class="sticky bottom-4 z-20 mx-auto flex w-fit max-w-full flex-wrap items-center gap-3 rounded-xl border bg-background/95 p-3 pl-5 shadow-2xl backdrop-blur"
		role="region"
		aria-label={t('save.pending')}
	>
		<span class="text-sm {blocked ? 'text-destructive' : ''}">{blocked || t('save.pending')}</span>
		<Button variant="ghost" size="sm" disabled={saving} onclick={ondiscard}>
			<Undo2 />{t('common.discard')}
		</Button>
		<Button size="sm" disabled={saving || !!blocked} onclick={save}>
			<Save />{t('common.save')}
		</Button>
	</div>
{/if}
