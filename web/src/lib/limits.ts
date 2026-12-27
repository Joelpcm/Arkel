/** What a number may be, so the panel says it before saving. The server checks it too. */
import type { Setting } from '$lib/api/types';
import { language, t, type Key } from '$lib/i18n';
import type { Values } from '$lib/presets';

export interface Limits {
	min?: number;
	/** It must be more than this, such as 0 when 0 stops everything. */
	above?: number;
	max?: number;
	integer?: boolean;
}

/** Points per level: the game takes 0 as 1, so the least is a little more than 0. */
const STAT: Limits = { above: 0, max: 10000 };
const CLAMP: Limits = { min: 0, max: 65535, integer: true };
const STAT_KEY =
	/^(PerLevelStatsMultiplier_(?:Player|DinoTamed|DinoTamed_Add|DinoTamed_Affinity|DinoWild)|PlayerBaseStatMultipliers|ItemStatClamps)\[(\d+)\]$/;
const NUMBER = /^[+-]?(\d+\.?\d*|\.\d+)(e[+-]?\d+)?$/i;

/** The limits of a setting, or null when it is not a number. */
export function limitsOf(key: string, settings: Setting[]): Limits | null {
	const stat = STAT_KEY.exec(key);
	if (stat) return stat[1] === 'ItemStatClamps' ? CLAMP : STAT;
	const setting = settings.find((one) => one.key === key);
	return setting?.kind === 'number' ? setting : null;
}

export interface Problem {
	reason: 'number' | 'integer' | 'above' | 'min' | 'max';
	limit?: number;
}

/** What is wrong with a value; empty is always fine: it is the game's own. */
export function problem(value: string, limits: Limits | null): Problem | null {
	const text = value.trim();
	if (!text || !limits) return null;
	if (!NUMBER.test(text)) return { reason: 'number' };
	const number = Number(text);
	if (!Number.isFinite(number)) return { reason: 'number' };
	if (limits.above !== undefined && number <= limits.above) {
		return { reason: 'above', limit: limits.above };
	}
	if (limits.min !== undefined && number < limits.min) return { reason: 'min', limit: limits.min };
	if (limits.max !== undefined && number > limits.max) return { reason: 'max', limit: limits.max };
	if (limits.integer && !Number.isInteger(number)) return { reason: 'integer' };
	return null;
}

/** Keys whose values would not be saved. */
export function invalid(values: Values, settings: Setting[]): string[] {
	return Object.entries(values)
		.filter(([key, value]) => problem(value ?? '', limitsOf(key, settings)) !== null)
		.map(([key]) => key);
}

const QUICK = [0.05, 0.1, 0.2, 0.25, 0.5, 0.75, 1, 1.5, 2, 3, 5, 10, 20, 50];
const LEVELS = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];

/** Usual values to choose from, or null when the number is better written. */
export function usual(setting: Setting): number[] | null {
	if (setting.kind !== 'number' || setting.integer) return null;
	const list =
		setting.key === 'OverrideOfficialDifficulty'
			? LEVELS
			: /(Multiplier|Scale)$/.test(setting.key)
				? QUICK
				: null;
	return list?.filter((number) => problem(String(number), setting) === null) ?? null;
}

/** A number as each language writes it, such as 0,5 in Spanish. */
export const written = (number: number) =>
	number.toLocaleString(language.current, { maximumFractionDigits: 6, useGrouping: false });

/** The name a person knows a setting by, such as "Health (Wild dino)". */
export function nameOf(key: string, settings: Setting[]): string {
	const stat = STAT_KEY.exec(key);
	if (!stat) return settings.find((one) => one.key === key)?.label[language.current] ?? key;
	const [, prefix, index] = stat;
	if (prefix === 'ItemStatClamps') return `${t('clamps.title')}: ${t(`clamp.${index}` as Key)}`;
	const group =
		prefix === 'PlayerBaseStatMultipliers'
			? 'Base'
			: prefix.replace('PerLevelStatsMultiplier_', '');
	return `${t(`stat.${index}` as Key)} (${t(`stats.${group}` as Key)})`;
}

export function explain(wrong: Problem): string {
	return t(`limits.${wrong.reason}`, { limit: written(wrong.limit ?? 0) });
}
