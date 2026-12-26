/** Starting points for the multipliers. Based on Obelisk ARK Panel (MIT). */
export type Values = Record<string, string>;

/** Whether a value is there and is not the game's own. */
export function isChanged(value: string | undefined, standard?: string): boolean {
	if (!value) return false;
	if (standard === undefined) return true;
	const same = value.toLowerCase() === standard.toLowerCase();
	return !same && !(standard !== '' && Number(value) === Number(standard));
}

export const presets: Record<string, Values> = {
	official: { OverrideOfficialDifficulty: '5', DifficultyOffset: '1' },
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
	'transfers'
];
