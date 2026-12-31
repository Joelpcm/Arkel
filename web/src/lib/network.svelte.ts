import { api } from '$lib/api/client';
import type { Network } from '$lib/api/types';
import { attempt } from '$lib/live.svelte';

/** Shared by every diagram of a page. */
export const network = $state<{ now: Network | null }>({ now: null });

export const loadNetwork = () =>
	attempt(async () => (network.now = await api.get<Network>('/network')));
