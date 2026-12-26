<script lang="ts">
	import { CalendarDays, ChevronLeft, ChevronRight } from '@lucide/svelte';
	import { getLocalTimeZone, parseDate, today } from '@internationalized/date';
	import { Calendar } from 'bits-ui';
	import { Button, buttonVariants } from '$lib/components/ui/button';
	import * as Popover from '$lib/components/ui/popover';
	import { language } from '$lib/i18n';

	let {
		value = $bindable(),
		id,
		label,
		class: className = 'w-full'
	}: {
		/** `2026-12-31` */
		value: string;
		id?: string;
		label?: string;
		class?: string;
	} = $props();

	let open = $state(false);
	let text = $derived(
		new Date(`${value}T12:00`).toLocaleDateString(language.current, {
			weekday: 'short',
			day: 'numeric',
			month: 'short',
			year: 'numeric'
		})
	);
</script>

<Popover.Root bind:open>
	<Popover.Trigger>
		{#snippet child({ props })}
			<Button
				variant="outline"
				class="justify-start font-normal {className}"
				aria-label={label && `${label}: ${text}`}
				{...props}
				{id}
			>
				<CalendarDays class="text-muted-foreground" />{text}
			</Button>
		{/snippet}
	</Popover.Trigger>
	<Popover.Content class="w-auto p-3" align="start">
		<Calendar.Root
			type="single"
			locale={language.current}
			weekStartsOn={1}
			fixedWeeks
			minValue={today(getLocalTimeZone())}
			bind:value={
				() => parseDate(value),
				(next) => {
					if (next) value = next.toString();
					open = false;
				}
			}
		>
			{#snippet children({ months, weekdays })}
				<Calendar.Header class="flex items-center justify-between pb-2">
					<Calendar.PrevButton class={buttonVariants({ variant: 'ghost', size: 'icon' })}>
						<ChevronLeft />
					</Calendar.PrevButton>
					<Calendar.Heading class="text-sm font-medium first-letter:uppercase" />
					<Calendar.NextButton class={buttonVariants({ variant: 'ghost', size: 'icon' })}>
						<ChevronRight />
					</Calendar.NextButton>
				</Calendar.Header>
				{#each months as month (month.value.toString())}
					<Calendar.Grid>
						<Calendar.GridHead>
							<Calendar.GridRow class="flex">
								{#each weekdays as day, index (index)}
									<Calendar.HeadCell class="w-9 text-xs font-normal text-muted-foreground">
										{day}
									</Calendar.HeadCell>
								{/each}
							</Calendar.GridRow>
						</Calendar.GridHead>
						<Calendar.GridBody>
							{#each month.weeks as week, index (index)}
								<Calendar.GridRow class="flex">
									{#each week as day (day.toString())}
										<Calendar.Cell date={day} month={month.value} class="p-0">
											<Calendar.Day
												class="flex h-9 w-9 cursor-pointer items-center justify-center rounded-md text-sm outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring data-disabled:pointer-events-none data-disabled:opacity-35 data-outside-month:opacity-35 data-selected:bg-teal-600 data-selected:text-white data-today:font-bold"
											/>
										</Calendar.Cell>
									{/each}
								</Calendar.GridRow>
							{/each}
						</Calendar.GridBody>
					</Calendar.Grid>
				{/each}
			{/snippet}
		</Calendar.Root>
	</Popover.Content>
</Popover.Root>
