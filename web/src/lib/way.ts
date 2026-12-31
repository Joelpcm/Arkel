import type { Network, Phase } from '$lib/api/types';

export type Tone = 'ok' | 'bad' | 'wait' | 'unknown';
export type StepName = 'player' | 'internet' | 'router' | 'machine' | 'map';
export interface Step {
	name: StepName;
	tone: Tone;
}

const OPEN: Record<Phase, Tone> = {
	running: 'ok',
	starting: 'wait',
	stopping: 'wait',
	stopped: 'bad',
	crashed: 'bad'
};

/** The steps to a map. From home, players do not cross the router. */
export function steps(network: Network, server: string, phase: Phase, outside: boolean): Step[] {
	const router = network.ways.find((way) => way.server === server)?.router ?? 'unknown';
	const all: (Step | false)[] = [
		{ name: 'player', tone: 'ok' },
		outside && { name: 'internet', tone: network.public ? 'ok' : 'unknown' },
		outside &&
			router !== 'none' && {
				name: 'router',
				tone: router === 'open' ? 'ok' : router === 'closed' ? 'bad' : 'unknown'
			},
		{ name: 'machine', tone: 'ok' },
		{ name: 'map', tone: OPEN[phase] }
	];
	return all.filter((step) => step !== false);
}

/** The one to look at: where it breaks, or what is not known. */
export const weakest = (all: Step[]): StepName =>
	(['bad', 'wait', 'unknown'] as const)
		.map((tone) => all.find((step) => step.tone === tone))
		.find(Boolean)?.name ?? 'map';
