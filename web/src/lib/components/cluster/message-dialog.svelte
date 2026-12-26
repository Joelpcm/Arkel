<script lang="ts">
	import Field from '$lib/components/field.svelte';
	import { Button } from '$lib/components/ui/button';
	import * as Dialog from '$lib/components/ui/dialog';
	import { Input } from '$lib/components/ui/input';
	import { t } from '$lib/i18n';

	let { onclose, onsend }: { onclose: () => void; onsend: (text: string) => void } = $props();
	let text = $state('');
</script>

<Dialog.Root open onOpenChange={(open) => !open && onclose()}>
	<Dialog.Content>
		<form
			class="space-y-5"
			onsubmit={(event) => {
				event.preventDefault();
				onsend(text.trim());
				onclose();
			}}
		>
			<Dialog.Header>
				<Dialog.Title>{t('clusters.message')}</Dialog.Title>
				<Dialog.Description>{t('clusters.message_text')}</Dialog.Description>
			</Dialog.Header>
			<Field id="cluster-message" label={t('clusters.message_label')}>
				<Input id="cluster-message" bind:value={text} maxlength={200} required />
			</Field>
			<Dialog.Footer>
				<Button type="button" variant="outline" onclick={onclose}>{t('common.cancel')}</Button>
				<Button type="submit" disabled={!text.trim()}>{t('clusters.message_action')}</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
