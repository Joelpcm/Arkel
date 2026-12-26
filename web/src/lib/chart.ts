import type { Usage } from '$lib/api/types';

export interface Dot {
	at: number;
	value: number;
}

/** Round marks for an axis, from 0 to the first one that covers `max`. */
export function ticks(max: number, unit = 1, whole = false): number[] {
	const top = Math.max(max / unit, whole ? 1 : 0.01);
	const rough = top / 3;
	const power = 10 ** Math.floor(Math.log10(rough));
	let step = [1, 2, 5, 10].map((times) => times * power).find((size) => size >= rough)!;
	if (whole) step = Math.max(1, Math.ceil(step));
	const count = Math.ceil(top / step - 1e-9);
	return Array.from({ length: count + 1 }, (_, index) => index * step * unit);
}

/** The line stops where the map was not running, or that is not known. */
export function pieces(
	points: Usage[],
	step: number,
	read: (point: Usage) => number | null
): Dot[][] {
	const result: Dot[][] = [];
	let before = -Infinity;
	for (const point of points) {
		const value = read(point);
		if (value === null) continue;
		if (point.at - before > step * 2) result.push([]);
		result.at(-1)!.push({ at: point.at, value });
		before = point.at;
	}
	return result;
}

/** Marks on whole hours or days, in the time of whoever looks. */
export function moments(from: number, to: number, most: number): number[] {
	const HOUR = 3600;
	const sizes = [HOUR, 2 * HOUR, 3 * HOUR, 6 * HOUR, 12 * HOUR, 24 * HOUR, 48 * HOUR, 168 * HOUR];
	const size = sizes.find((other) => (to - from) / other <= most) ?? 336 * HOUR;
	const offset = new Date(to * 1000).getTimezoneOffset() * 60;
	const result = [];
	for (let at = Math.ceil((from - offset) / size) * size + offset; at <= to; at += size) {
		result.push(at);
	}
	return result;
}
