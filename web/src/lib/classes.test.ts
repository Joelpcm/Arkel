import { expect, test } from 'vitest';
import type { GameClass } from '$lib/api/types';
import { arrange } from './classes';

test('what matters comes first', () => {
	const item = (name: string, from = 'ARK'): GameClass => ({ class: `${name}_C`, name, from });
	const list = [
		item('Zeta'),
		item('Dodo_Character_BP'),
		item('Alfa'),
		item('Wyvern', 'Scorched Earth'),
		item('Rex_Character_BP'),
		item('Mia')
	];
	const parts = arrange(list, 'creatures', new Set(['Mia_C']), 'Scorched Earth');
	expect(parts.map(({ part, items }) => [part, items.map(({ name }) => name)])).toEqual([
		['changed', ['Mia']],
		['common', ['Rex_Character_BP', 'Dodo_Character_BP']],
		['map', ['Wyvern']],
		['rest', ['Alfa', 'Zeta']]
	]);
	expect(arrange([], 'items', new Set(), 'The Island')).toEqual([]);
});
