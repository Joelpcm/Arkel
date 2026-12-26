import { expect, test } from 'vitest';
import { byClass, parse, text } from './rules';
import { filled, READY, take, use, type State } from './templates';

const mine: State = {
	values: { XPMultiplier: '2', 'PerLevelStatsMultiplier_Player[7]': '3', Message: '' },
	rules: {
		NPCReplacements: ['(FromClassName="Dodo_C",ToClassName="Rex_C")'],
		OverrideNamedEngramEntries: ['x']
	}
};

test('only what belongs to the chosen parts is taken', () => {
	expect(filled(mine)).toEqual(['form', 'stats', 'creatures', 'engrams']);
	expect(take(mine, ['stats', 'creatures'])).toEqual({
		values: { 'PerLevelStatsMultiplier_Player[7]': '3' },
		rules: { NPCReplacements: mine.rules.NPCReplacements }
	});
});

test('a template replaces its parts and nothing else', () => {
	const template: State = { values: { TamingSpeedMultiplier: '5' }, rules: {} };
	expect(use(mine, template, ['form', 'creatures'])).toEqual({
		values: { TamingSpeedMultiplier: '5', 'PerLevelStatsMultiplier_Player[7]': '3' },
		rules: { OverrideNamedEngramEntries: ['x'] }
	});
});

test('the ready made ones add to what there is', () => {
	const classes = {
		engrams: ['EngramEntry_TekBed_C', 'EngramEntry_Bow_C', 'EngramEntry_TriRoof_Tek_C'].map(
			(name) => ({
				class: name,
				name,
				from: 'ARK'
			})
		)
	};
	const swaps = byClass(READY.giants.add(mine).rules.NPCReplacements, 'FromClassName');
	expect([...swaps.keys()].slice(0, 2)).toEqual(['Dodo_C', 'Gigant_Character_BP_C']);
	expect(text(swaps.get('Gigant_Character_BP_C')!, 'ToClassName')).toBe('');

	const tek = byClass(READY.tek.add(mine, classes).rules.EngramEntryAutoUnlocks, 'EngramClassName');
	expect([...tek.keys()]).toEqual(['EngramEntry_TekBed_C', 'EngramEntry_TriRoof_Tek_C']);

	const own = '(SupplyCrateClassString="SupplyCrate_Level03_C")';
	const { rules } = READY.beacons.add({
		values: {},
		rules: { ConfigOverrideSupplyCrateItems: [own] }
	});
	expect(rules.ConfigOverrideSupplyCrateItems).toHaveLength(12);
	expect(rules.ConfigOverrideSupplyCrateItems[0]).toBe(own);
	expect(typeof parse(rules.ConfigOverrideSupplyCrateItems[1])).toBe('object');
	expect(READY.breeding.add(mine).values).toMatchObject({ XPMultiplier: '2' });
});
