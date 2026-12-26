<script lang="ts">
	import { Check, Copy } from '@lucide/svelte';
	import { Button } from '$lib/components/ui/button';
	import { t } from '$lib/i18n';

	let { text }: { text: string } = $props();
	let done = $state(false);

	async function copy() {
		try {
			await navigator.clipboard.writeText(text);
		} catch {
			// Browsers only offer the clipboard over HTTPS.
			const area = document.createElement('textarea');
			area.value = text;
			document.body.append(area);
			area.select();
			document.execCommand('copy');
			area.remove();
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
