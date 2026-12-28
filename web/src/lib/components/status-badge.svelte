<script lang="ts">
	import type { Phase } from '$lib/api/types';
	import { PHASE_COLOR, phaseName } from './status';

	/** `onmap` over a landscape, which may have any color. */
	let { phase, onmap = false }: { phase: Phase; onmap?: boolean } = $props();
</script>

<span
	class="inline-flex w-fit items-center gap-2 text-sm font-medium whitespace-nowrap {onmap
		? 'dark rounded-md bg-[#07131a]/70 px-2.5 py-1 text-white'
		: PHASE_COLOR[phase].text}"
>
	<span class="h-2 w-2 rounded-full {PHASE_COLOR[phase].dot}"></span>
	{phaseName(phase)}
</span>
