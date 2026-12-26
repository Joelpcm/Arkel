import { t } from '$lib/i18n';

/**
 * The seasonal events of the game: official mods that anyone can use at any
 * time. The dates are the ones of the official servers in 2026; every year
 * they move a few days.
 */
export interface Season {
	id: 'winter' | 'love' | 'easter' | 'summer' | 'fear' | 'turkey';
	mod: number;
	/** Month and day. */
	from: [number, number];
	to: [number, number];
}

export const SEASONS: Season[] = [
	{ id: 'winter', mod: 927090, from: [12, 22], to: [1, 11] },
	{ id: 'love', mod: 927084, from: [2, 12], to: [2, 19] },
	{ id: 'easter', mod: 877745, from: [4, 1], to: [4, 15] },
	{ id: 'summer', mod: 927091, from: [7, 17], to: [8, 5] },
	{ id: 'fear', mod: 877752, from: [10, 28], to: [11, 11] },
	{ id: 'turkey', mod: 927083, from: [11, 25], to: [12, 1] }
];

/** The next time it happens, or the one happening now, at noon. In seconds. */
export function nextDates({ from, to }: Season, now = new Date()): { start: number; end: number } {
	const at = (year: number, [month, day]: [number, number]) =>
		new Date(year, month - 1, day, 12).getTime();
	// One that started last year may not be over.
	for (let year = now.getFullYear() - 1; ; year++) {
		const end = at(from[0] > to[0] ? year + 1 : year, to);
		if (end > now.getTime()) return { start: at(year, from) / 1000, end: end / 1000 };
	}
}

/** The ones that come first go first. */
export const upcoming = (now = new Date()) =>
	[...SEASONS].sort((a, b) => nextDates(a, now).start - nextDates(b, now).start);

/** `known` is what the panel knows, which may be just the number. */
export function modName(mod: number, known?: string): string {
	const season = SEASONS.find((other) => other.mod === mod);
	if (season) return t(`season.${season.id}`);
	return known && known !== String(mod) ? known : t('mods.unnamed', { id: mod });
}
