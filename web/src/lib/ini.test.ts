import { describe, expect, it } from 'vitest';
import { check } from './ini';

describe('INI warnings', () => {
	it('accept a normal file', () => {
		const text =
			'; note\n[A]\nX=1\nConfigOverrideItemMaxQuantity=(a)\nConfigOverrideItemMaxQuantity=(b)\n[B]\nX=2';
		expect(check(text)).toEqual([]);
	});
	it('find each mistake', () => {
		expect(check('X=1\n[A]\nnonsense\nY=1\ny=2')).toEqual([
			{ line: 1, kind: 'section' },
			{ line: 3, kind: 'pair' },
			{ line: 5, kind: 'repeated', key: 'y' }
		]);
	});
});
