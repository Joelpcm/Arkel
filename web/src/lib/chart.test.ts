import { expect, test } from 'vitest';
import { moments, pieces, ticks } from './chart';

test('axes end on a round number that covers everything', () => {
	expect(ticks(140)).toEqual([0, 50, 100, 150]);
	expect(ticks(0, 1, true)).toEqual([0, 1]);
	expect(ticks(4, 1, true)).toEqual([0, 2, 4]);
	expect(ticks(11.2 * 1024 ** 3, 1024 ** 3).at(-1)).toBe(15 * 1024 ** 3);
});

test('a stopped map leaves a gap', () => {
	const at = (time: number) => ({ at: time, cpu: 1, memory: 1, players: 1, fps: null });
	const lines = pieces([at(0), at(60), at(120), at(600)], 60, (point) => point.cpu);
	expect(lines.map((line) => line.length)).toEqual([3, 1]);
	expect(pieces([at(0), at(60)], 60, (point) => point.fps)).toEqual([]);
});

test('few enough marks', () => {
	expect(moments(0, 86400, 6).length).toBeLessThanOrEqual(7);
	expect(moments(0, 30 * 86400, 6).length).toBeLessThanOrEqual(7);
});
