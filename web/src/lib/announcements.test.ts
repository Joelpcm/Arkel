import { describe, expect, it } from 'vitest';
import { EXAMPLES, problem } from './announcements';

describe('announcements', () => {
	it('are for everybody and short', () => {
		expect(problem('Únete al Discord')).toBeNull();
		expect(problem('Hola {jugador}')).toBe('player');
		expect(problem('Hi {player}')).toBe('player');
		expect(problem('a'.repeat(201))).toBe('long');
		expect(problem(` ${'a'.repeat(200)} `)).toBeNull();
	});

	it('come with good examples', () => {
		for (const example of EXAMPLES) {
			expect(problem(example.es)).toBeNull();
			expect(problem(example.en)).toBeNull();
		}
	});
});
