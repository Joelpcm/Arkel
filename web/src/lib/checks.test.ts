import { describe, expect, it } from 'vitest';
import type { Check } from '$lib/api/types';
import { byWorst, connection, words } from './checks';
import { es } from './i18n/es';

const check = (id: string, says: string, values = {}, outcome: Check['outcome'] = 'ok') =>
	({ id, says, values, outcome }) as Check;

describe('checks', () => {
	it('puts the worst first and keeps the order of the others', () => {
		const list = [
			check('a', ''),
			check('b', '', {}, 'warn'),
			check('c', '', {}, 'bad'),
			check('d', '')
		];
		expect(byWorst(list).map(({ id }) => id)).toEqual(['c', 'b', 'a', 'd']);
	});

	it('fills in the figures', () => {
		const { text, fix } = words(check('disk', 'low', { free: 3 * 1024 ** 3 }));
		expect(text).toContain('3 GB');
		expect(fix).toBeTruthy();
		expect(words(check('clock', 'off', { seconds: 300 })).text).toContain('5 min');
		expect(words(check('new', 'thing')).text).toBe('new: thing');
	});

	it('knows a safe connection', () => {
		const says = (protocol: string, host: string) => connection(protocol, host)[0].says;
		expect(says('http:', '192.168.1.5')).toBe('missing');
		expect(says('https:', 'ark.example.com')).toBe('fine');
		expect(says('http:', 'localhost')).toBe('fine');
	});

	it('has the words of all that the panel can say', async () => {
		const { readFileSync } = await import('node:fs');
		const source = readFileSync('../src/diagnosis.rs', 'utf8').split('#[cfg(test)]')[0];
		const said = [...source.matchAll(/check\("(\w+)", Outcome::\w+, "(\w+)"/g)];
		expect(said.length).toBeGreaterThan(20);
		for (const [, id, says] of said) expect(es).toHaveProperty([`check.${id}.${says}`]);
	});
});
