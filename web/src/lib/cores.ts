/** The processor: how much a map uses of what it may, and the cores of the machine. */
import type { CoreSample } from '$lib/api/types';

/** At most this many small charts: more cores are put together, so the page keeps its shape. */
export const MOST = 16;
/** Samples kept, five seconds apart: five minutes. */
export const KEEP = 60;

export interface CoreGroup {
	/** First and last core, counted from 0. */
	from: number;
	to: number;
	/** Percent now. */
	now: number;
	/** Percent in each sample, the oldest first. */
	series: number[];
}

export const average = (values: number[]) =>
	values.length ? values.reduce((sum, value) => sum + value, 0) / values.length : 0;

/** One group per core, or fewer groups of neighbours when there are many. */
export function groups(samples: CoreSample[], most = MOST): CoreGroup[] {
	const count = samples.at(-1)?.cores.length ?? 0;
	const size = Math.ceil(count / most);
	const usable = samples.filter((sample) => sample.cores.length === count);
	const result: CoreGroup[] = [];
	for (let from = 0; from < count; from += size) {
		const to = Math.min(count, from + size) - 1;
		const series = usable.map((sample) => average(sample.cores.slice(from, to + 1)));
		result.push({ from, to, now: series.at(-1) ?? 0, series });
	}
	return result;
}

/** Limits to choose from, in hundredths of a core: halves up to 8, then whole cores, then every 4. */
export function cpuSteps(cpus: number): number[] {
	const all = cpus * 100;
	const steps: number[] = [];
	for (let value = 100; value <= all; value += value < 800 ? 50 : value < 1600 ? 100 : 400) {
		steps.push(value);
	}
	if (steps.at(-1) !== all) steps.push(all);
	return steps;
}

/** What a map may use, in hundredths of a core: its limit or every core. */
export const room = (limit: number, cpus: number) => limit || cpus * 100;

/** Percent of what it may use, from the percent of one core the engine gives. */
export const share = (cpu: number, limit: number, cpus: number) => (100 * cpu) / room(limit, cpus);
