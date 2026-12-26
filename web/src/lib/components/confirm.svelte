<script lang="ts">
	import * as Dialog from '$lib/components/ui/alert-dialog';
	import { buttonVariants } from '$lib/components/ui/button';
	import { question } from '$lib/confirm.svelte';
	import { t } from '$lib/i18n';
</script>

<Dialog.Root bind:open={() => question.current !== null, (open) => !open && question.answer(false)}>
	{#if question.current}
		{@const { title, text, action, danger } = question.current}
		<Dialog.Content>
			<Dialog.Header>
				<Dialog.Title>{title}</Dialog.Title>
				<Dialog.Description class="whitespace-pre-line">{text}</Dialog.Description>
			</Dialog.Header>
			<Dialog.Footer>
				<Dialog.Cancel>{t('common.cancel')}</Dialog.Cancel>
				<Dialog.Action
					class={danger ? buttonVariants({ variant: 'destructive' }) : ''}
					onclick={() => question.answer(true)}
				>
					{action}
				</Dialog.Action>
			</Dialog.Footer>
		</Dialog.Content>
	{/if}
</Dialog.Root>
