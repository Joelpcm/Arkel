<script lang="ts">
	import type { Phase } from '$lib/api/types';
	import { Badge } from '$lib/components/ui/badge';
	import { PHASE_COLOR, phaseName } from './status';

	let { phase }: { phase: Phase } = $props();
</script>

<Badge variant="outline" class="gap-1.5 {PHASE_COLOR[phase].badge}">
	<span class="h-1.5 w-1.5 rounded-full {PHASE_COLOR[phase].dot}"></span>
	{phaseName(phase)}
</Badge>
