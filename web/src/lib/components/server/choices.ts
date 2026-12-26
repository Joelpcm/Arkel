import type { Option } from '$lib/components/pick.svelte';
import { t } from '$lib/i18n';

/** The usual values plus the current one, in order. */
function withCurrent(values: number[], current: number): number[] {
	return [...new Set([...values, current])].sort((a, b) => a - b);
}

export const playerOptions = (current: number): Option[] =>
	withCurrent([2, 4, 6, 8, 10, 15, 20, 30, 40, 50, 70, 100, 127], current).map((value) => ({
		value: String(value),
		label: String(value)
	}));

export const memoryOptions = (current: number): Option[] =>
	withCurrent([0, ...[12, 14, 16, 20, 24, 32, 48].map((gb) => gb * 1024)], current).map(
		(value) => ({
			value: String(value),
			label: value === 0 ? t('options.no_limit') : `${Math.round(value / 102.4) / 10} GB`
		})
	);

/** Start options that make sense to choose from a list. */
export const START_ARGS = [
	'ForceRespawnDinos',
	'ForceAllowCaveFlyers',
	'NoTransferFromFiltering',
	'exclusivejoin',
	'noundermeshkilling',
	'DisableCustomCosmetics'
] as const;
