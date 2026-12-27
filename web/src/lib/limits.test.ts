import { describe, expect, it } from 'vitest';
import type { Setting } from '$lib/api/types';
import { invalid, limitsOf, nameOf, problem, usual } from './limits';
import { presets } from './presets';
import catalog from '../../../src/catalog.json';

const setting = (key: string, more: Partial<Setting> = {}): Setting => ({
	key,
	category: 'rates',
	kind: 'number',
	file: 'user',
	label: { es: key, en: key },
	...more
});
const SETTINGS = [
	setting('XPMultiplier', { above: 0, max: 10000 }),
	setting('SupplyCrateLootQualityMultiplier', { min: 1, max: 5 }),
	setting('MaxTributeDinos', { min: 20, integer: true }),
	setting('OverrideOfficialDifficulty', { min: 0, max: 100 }),
	setting('ServerPVE', { kind: 'bool' })
];

describe('limits', () => {
	it('say what is wrong with a number', () => {
		const xp = limitsOf('XPMultiplier', SETTINGS);
		expect(problem('', xp)).toBeNull();
		expect(problem(' 2.5 ', xp)).toBeNull();
		expect(problem('0', xp)).toEqual({ reason: 'above', limit: 0 });
		expect(problem('-1', xp)).toEqual({ reason: 'above', limit: 0 });
		expect(problem('20000', xp)).toEqual({ reason: 'max', limit: 10000 });
		expect(problem('abc', xp)).toEqual({ reason: 'number' });
		expect(problem('0x10', xp)).toEqual({ reason: 'number' });
		expect(problem('Infinity', xp)).toEqual({ reason: 'number' });
		const dinos = limitsOf('MaxTributeDinos', SETTINGS);
		expect(problem('5', dinos)).toEqual({ reason: 'min', limit: 20 });
		expect(problem('25.5', dinos)).toEqual({ reason: 'integer' });
		expect(problem('yes', limitsOf('ServerPVE', SETTINGS))).toBeNull();
	});

	it('know the stats tables', () => {
		expect(problem('0', limitsOf('PerLevelStatsMultiplier_DinoWild[0]', SETTINGS))).toEqual({
			reason: 'above',
			limit: 0
		});
		expect(problem('0.01', limitsOf('PerLevelStatsMultiplier_Player[7]', SETTINGS))).toBeNull();
		expect(problem('1.5', limitsOf('ItemStatClamps[1]', SETTINGS))).toEqual({ reason: 'integer' });
		expect(limitsOf('PerLevelStatsMultiplier_Other[0]', SETTINGS)).toBeNull();
	});

	it('name the settings as people know them', () => {
		expect(nameOf('XPMultiplier', SETTINGS)).toBe('XPMultiplier');
		expect(nameOf('PerLevelStatsMultiplier_DinoWild[0]', SETTINGS)).toBe('Salud (Dino salvaje)');
		expect(nameOf('PlayerBaseStatMultipliers[7]', SETTINGS)).toBe('Peso (Jugador: al empezar)');
		expect(nameOf('Other', SETTINGS)).toBe('Other');
	});

	it('find the values that would not be saved', () => {
		const values = { XPMultiplier: '0', MaxTributeDinos: '30', ServerPVE: 'True', Unknown: 'x' };
		expect(invalid(values, SETTINGS)).toEqual(['XPMultiplier']);
	});

	it('offer usual values inside the limits', () => {
		expect(usual(SETTINGS[0])).toContain(0.05);
		expect(usual(SETTINGS[1])).toEqual([1, 1.5, 2, 3, 5]);
		expect(usual(SETTINGS[2])).toBeNull();
		expect(usual(SETTINGS[3])).toEqual([1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
	});

	it('are kept by the presets and the defaults of the game', () => {
		const all = catalog as Setting[];
		for (const [name, values] of Object.entries(presets)) {
			expect(invalid(values, all), name).toEqual([]);
			for (const key of Object.keys(values))
				expect(
					limitsOf(key, all) !== null || values[key].match(/^(True|False)$/),
					key
				).toBeTruthy();
		}
		for (const one of all)
			expect(problem(one.default ?? '', limitsOf(one.key, all)), one.key).toBeNull();
	});
});
