<script lang="ts">
	import { Check, Copy } from '@lucide/svelte';
	import { Button } from '$lib/components/ui/button';
	import { t } from '$lib/i18n';
	import { toast } from 'svelte-sonner';

	let { text }: { text: string } = $props();
	let done = $state(false);

	async function copy(event: MouseEvent) {
		const button = event.currentTarget as HTMLElement;
		try {
			await navigator.clipboard.writeText(text);
		} catch {
			// Browsers only offer the clipboard over HTTPS.
			const area = document.createElement('textarea');
			area.value = text;
			area.readOnly = true;
			area.className = 'fixed opacity-0';
			// Beside the button: a dialog does not let the focus out.
			button.after(area);
			area.focus({ preventScroll: true });
			area.select();
			const copied = document.execCommand('copy');
			area.remove();
			button.focus({ preventScroll: true });
			if (!copied) return void toast.error(t('common.not_copied'));
		}
		done = true;
		setTimeout(() => (done = false), 1500);
	}
</script>

<Button
	variant="ghost"
	size="icon"
	class="h-8 w-8 shrink-0"
	onclick={copy}
	title={done ? t('common.copied') : t('common.copy')}
	aria-label={done ? t('common.copied') : t('common.copy')}
>
	{#if done}<Check class="text-green-500" />{:else}<Copy />{/if}
</Button>
