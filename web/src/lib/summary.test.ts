import { describe, expect, it } from 'vitest';
import { hours } from './summary';

describe('time played', () => {
	it('is short to read', () => {
		expect(hours(59)).toBe('0 min');
		expect(hours(45 * 60)).toBe('45 min');
		expect(hours(3 * 3600 + 20 * 60)).toBe('3 h 20 min');
		expect(hours(27 * 3600 + 20 * 60)).toBe('27 h');
	});
});
