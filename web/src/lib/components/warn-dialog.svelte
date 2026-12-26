<script lang="ts">
	import { Button } from '$lib/components/ui/button';
	import * as Dialog from '$lib/components/ui/dialog';
	import WarnField from '$lib/components/warn-field.svelte';
	import { t } from '$lib/i18n';

	let {
		title,
		text,
		action,
		onclose,
		onaccept
	}: {
		title: string;
		text: string;
		action: string;
		onclose: () => void;
		onaccept: (minutes: number) => void;
	} = $props();

	let minutes = $state(5);
</script>

<Dialog.Root open onOpenChange={(open) => !open && onclose()}>
	<Dialog.Content>
		<Dialog.Header>
			<Dialog.Title>{title}</Dialog.Title>
			<Dialog.Description>{text}</Dialog.Description>
		</Dialog.Header>
		<WarnField bind:minutes />
		<Dialog.Footer>
			<Button variant="outline" onclick={onclose}>{t('common.cancel')}</Button>
			<Button
				onclick={() => {
					onaccept(minutes);
					onclose();
				}}
			>
				{action}
			</Button>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
