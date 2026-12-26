import { describe, expect, it } from 'vitest';
import { en } from './en';
import { es } from './es';

const names = (text: string) => [...text.matchAll(/\{(\w+)\}/g)].map((match) => match[1]).sort();

describe('translations', () => {
	it('use the same values in both languages', () => {
		for (const key of Object.keys(es) as (keyof typeof es)[]) {
			expect(names(en[key]), key).toEqual(names(es[key]));
		}
	});
	it('are never empty', () => {
		for (const table of [es, en]) {
			for (const [key, text] of Object.entries(table)) expect(text.trim(), key).not.toBe('');
		}
	});
});
