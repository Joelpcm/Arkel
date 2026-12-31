/** Starting points for the multipliers. Based on Obelisk ARK Panel (MIT). */
export type Values = Record<string, string>;

/** Whether a value is there and is not the game's own. */
export function isChanged(value: string | undefined, standard?: string): boolean {
	if (!value) return false;
	if (standard === undefined) return true;
	const same = value.toLowerCase() === standard.toLowerCase();
	return !same && !(standard !== '' && Number(value) === Number(standard));
}

/**
 * What each point spent on a level gives, a bit over the game's own. Left as
 * they are: melee and the health of tamed dinos, which the game keeps low on
 * purpose and unbalance fights the most, and speed, which is off in the game.
 */
export const RECOMMENDED_STATS: Values = {
	'PerLevelStatsMultiplier_Player[0]': '1.5', // health
	'PerLevelStatsMultiplier_Player[1]': '1.5', // stamina
	'PerLevelStatsMultiplier_Player[3]': '2', // oxygen
	'PerLevelStatsMultiplier_Player[4]': '1.5', // food
	'PerLevelStatsMultiplier_Player[5]': '1.5', // water
	'PerLevelStatsMultiplier_Player[7]': '2', // weight
	'PerLevelStatsMultiplier_Player[10]': '2', // fortitude
	'PerLevelStatsMultiplier_DinoTamed[1]': '1.5',
	'PerLevelStatsMultiplier_DinoTamed[4]': '1.5',
	'PerLevelStatsMultiplier_DinoTamed[7]': '2'
};

export const presets: Record<string, Values> = {
	official: { OverrideOfficialDifficulty: '5', DifficultyOffset: '1' },
	recommended: {
		// What unofficial PvE servers often run: faster than official, but
		// with the game still worth playing. Breeding is the slowest part, so
		// it goes faster than the rest.
		OverrideOfficialDifficulty: '5',
		DifficultyOffset: '1',
		XPMultiplier: '3',
		HarvestAmountMultiplier: '3',
		TamingSpeedMultiplier: '5',
		MatingSpeedMultiplier: '3',
		MatingIntervalMultiplier: '0.1',
		LayEggIntervalMultiplier: '0.5',
		EggHatchSpeedMultiplier: '10',
		BabyMatureSpeedMultiplier: '10',
		// As many cuddles as on official servers, for the same imprinting.
		BabyCuddleIntervalMultiplier: '0.1',
		CropGrowthSpeedMultiplier: '3',
		ItemStackSizeMultiplier: '3',
		...RECOMMENDED_STATS,
		AlwaysAllowStructurePickup: 'True',
		AllowAnyoneBabyImprintCuddle: 'True',
		AllowFlyerCarryPvE: 'True',
		bAllowUnlimitedRespecs: 'True'
	},
	...Object.fromEntries([2, 3, 5, 10].map((times) => [`x${times}`, boosted(times)])),
	solo: {
		OverrideOfficialDifficulty: '5',
		DifficultyOffset: '1',
		bUseSingleplayerSettings: 'True',
		AllowAnyoneBabyImprintCuddle: 'True',
		BabyImprintAmountMultiplier: '2',
		DisableStructureDecayPvE: 'True',
		DisableDinoDecayPvE: 'True',
		AlwaysAllowStructurePickup: 'True',
		ShowMapPlayerLocation: 'True'
	}
};

function boosted(times: number): Values {
	const more = String(times);
	const less = String(Number((1 / times).toFixed(3)));
	return {
		OverrideOfficialDifficulty: '5',
		DifficultyOffset: '1',
		XPMultiplier: more,
		TamingSpeedMultiplier: more,
		HarvestAmountMultiplier: more,
		MatingSpeedMultiplier: more,
		EggHatchSpeedMultiplier: more,
		BabyMatureSpeedMultiplier: more,
		CropGrowthSpeedMultiplier: more,
		MatingIntervalMultiplier: less,
		BabyCuddleIntervalMultiplier: less,
		LayEggIntervalMultiplier: less
	};
}

/** Numbers the presets set: choosing one with rates takes away the others. */
export const RATES = [
	...new Set(
		[presets.x2, presets.recommended].flatMap((values) =>
			Object.keys(values).filter((key) => values[key] !== 'True')
		)
	)
];

/** The ones shown first in the wizard. */
export const MAIN_MULTIPLIERS = [
	'XPMultiplier',
	'TamingSpeedMultiplier',
	'HarvestAmountMultiplier',
	'EggHatchSpeedMultiplier',
	'BabyMatureSpeedMultiplier',
	'MatingIntervalMultiplier',
	'BabyCuddleIntervalMultiplier',
	'OverrideOfficialDifficulty'
];

export const CATEGORIES = [
	'general',
	'interface',
	'rates',
	'experience',
	'players',
	'dinos',
	'breeding',
	'structures',
	'tribes',
	'transfers',
	'colony'
];
