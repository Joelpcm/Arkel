import { describe, expect, it } from 'vitest';
import { cpuSteps, groups, share } from './cores';

const sample = (at: number, cores: number[]) => ({ at, cores });

describe('cores', () => {
	it('can be limited by halves while they are few', () => {
		expect(cpuSteps(4)).toEqual([100, 150, 200, 250, 300, 350, 400]);
		expect(cpuSteps(1)).toEqual([100]);
		const many = cpuSteps(64);
		expect(many.slice(0, 3)).toEqual([100, 150, 200]);
		expect(many).toContain(800);
		expect(many).toContain(1600);
		expect(many.at(-1)).toBe(6400);
		expect(many.length).toBeLessThan(40);
		expect(cpuSteps(10).at(-1)).toBe(1000);
	});

	it('are shown one by one up to 16, then together', () => {
		const four = groups([sample(1, [10, 20, 30, 40]), sample(2, [50, 0, 100, 40])]);
		expect(four.map((group) => [group.from, group.to, group.now])).toEqual([
			[0, 0, 50],
			[1, 1, 0],
			[2, 2, 100],
			[3, 3, 40]
		]);
		expect(four[0].series).toEqual([10, 50]);
		const many = groups([
			sample(
				1,
				Array.from({ length: 64 }, (_, index) => index)
			)
		]);
		expect(many).toHaveLength(16);
		expect([many[0].from, many[0].to, many[0].now]).toEqual([0, 3, 1.5]);
		expect(groups([sample(1, Array(20).fill(5))])).toHaveLength(10);
		expect(groups([])).toEqual([]);
	});

	it('say how much of its room a map uses', () => {
		expect(share(132, 0, 4)).toBe(33);
		expect(share(100, 250, 4)).toBe(40);
	});
});
