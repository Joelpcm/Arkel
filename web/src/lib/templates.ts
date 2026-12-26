import type { GameClasses, TemplatePart } from '$lib/api/types';
import type { Values } from '$lib/presets';
import { change, changeAll, LISTS, list, make, quote, type Rules } from '$lib/rules';

export interface State {
	values: Values;
	rules: Rules;
}

export const PARTS: TemplatePart[] = [
	'form',
	'stats',
	'levels',
	'creatures',
	'areas',
	'engrams',
	'items',
	'crates'
];

/** Where each setting is edited. */
export function partOf(key: string): TemplatePart {
	if (key.includes('[') || key === 'ClampItemStats') return 'stats';
	if (['bAutoUnlockAllEngrams', 'bOnlyAllowSpecifiedEngrams'].includes(key)) return 'engrams';
	return 'form';
}
const listsOf = (part: TemplatePart): string[] =>
	part === 'form' || part === 'stats' ? [] : LISTS[part];

/** Only what belongs to some parts. */
export function take({ values, rules }: State, parts: TemplatePart[]): State {
	const keys = parts.flatMap(listsOf);
	return {
		values: Object.fromEntries(
			Object.entries(values).filter(([key, value]) => value && parts.includes(partOf(key)))
		),
		rules: Object.fromEntries(
			Object.entries(rules).filter(([key, lines]) => lines.length > 0 && keys.includes(key))
		)
	};
}

/** The parts that have something. */
export const filled = (state: State): TemplatePart[] =>
	PARTS.filter((part) => {
		const { values, rules } = take(state, [part]);
		return Object.keys(values).length + Object.keys(rules).length > 0;
	});

/** Some parts become the ones of a template; the others stay. */
export function use(state: State, template: State, parts: TemplatePart[]): State {
	const others = take(
		state,
		PARTS.filter((part) => !parts.includes(part))
	);
	const mine = take(template, parts);
	return {
		values: { ...others.values, ...mine.values },
		rules: { ...others.rules, ...mine.rules }
	};
}

// -------------------------------------------------------------- Ready made

const GIANTS = ['Gigant_Character_BP_C', 'Carcha_Character_BP_C', 'Titanosaur_Character_BP_C'];

/** Resources for each beacon, by its level. */
const BEACONS: Record<string, Record<string, number>> = {
	'03': { Wood: 200, Stone: 200, Fibers: 200, Hide: 100 },
	'15': { MetalIngot: 100, ChitinPaste: 50, Hide: 200 },
	'25': { MetalIngot: 200, ChitinPaste: 100, Crystal: 100 },
	'35': { MetalIngot: 300, Polymer: 50, Electronics: 50 },
	'45': { Polymer: 100, Electronics: 100, BlackPearl: 50 },
	'60': { Polymer: 200, Electronics: 200, BlackPearl: 100 }
};

const lot = (resources: Record<string, number>) =>
	make({
		MinNumItems: String(Object.keys(resources).length),
		MaxNumItems: String(Object.keys(resources).length),
		NumItemsPower: '1.0',
		SetWeight: '1.0',
		bItemsRandomWithoutReplacement: 'True',
		ItemEntries: list(
			Object.entries(resources).map(([name, count]) =>
				make({
					EntryWeight: '1.0',
					ItemClassStrings: list([quote(`PrimalItemResource_${name}_C`)]),
					ItemsWeights: list(['1.0']),
					MinQuantity: String(count),
					MaxQuantity: String(count),
					MinQuality: '1.0',
					MaxQuality: '1.0',
					bForceBlueprint: 'False',
					ChanceToBeBlueprintOverride: '0.0'
				})
			)
		)
	});

/** They add to what there is, without taking anything away. */
export const READY = {
	giants: {
		part: 'creatures',
		add: ({ values, rules }) => ({
			values,
			rules: {
				...rules,
				NPCReplacements: GIANTS.reduce(
					(lines, name) =>
						change(
							lines,
							'FromClassName',
							name,
							make({ FromClassName: quote(name), ToClassName: quote('') })
						),
					rules.NPCReplacements ?? []
				)
			}
		})
	},
	beacons: {
		part: 'crates',
		add: ({ values, rules }) => {
			const key = 'ConfigOverrideSupplyCrateItems';
			const crates = Object.entries(BEACONS).flatMap(([level, resources]) =>
				['', '_Double'].map((end) => {
					const name = `SupplyCrate_Level${level}${end}_C`;
					const crate = make({
						SupplyCrateClassString: quote(name),
						MinItemSets: '1',
						MaxItemSets: '1',
						NumItemSetsPower: '1.0',
						bSetsRandomWithoutReplacement: 'True',
						bAppendItemSets: 'True',
						ItemSets: list([lot(resources)])
					});
					return [name, crate] as const;
				})
			);
			// Those already changed stay as they are.
			const mine = crates.filter(
				([name]) => !(rules[key] ?? []).some((line) => line.includes(quote(name)))
			);
			return {
				values,
				rules: {
					...rules,
					[key]: changeAll(rules[key], 'SupplyCrateClassString', new Map(mine))
				}
			};
		}
	},
	tek: {
		part: 'engrams',
		add: ({ values, rules }, classes) => {
			const names = (classes.engrams ?? [])
				.map((item) => item.class)
				.filter((name) => /Tek(?=[A-Z_])/.test(name));
			const nodes = names.map(
				(name) => [name, make({ EngramClassName: quote(name), LevelToAutoUnlock: '100' })] as const
			);
			return {
				values,
				rules: {
					...rules,
					EngramEntryAutoUnlocks: changeAll(
						rules.EngramEntryAutoUnlocks,
						'EngramClassName',
						new Map(nodes)
					)
				}
			};
		}
	},
	breeding: {
		part: 'form',
		add: ({ values, rules }) => ({
			values: {
				...values,
				MatingIntervalMultiplier: '0.1',
				EggHatchSpeedMultiplier: '10',
				BabyMatureSpeedMultiplier: '10',
				BabyCuddleIntervalMultiplier: '0.1',
				BabyImprintAmountMultiplier: '2'
			},
			rules
		})
	},
	stacks: {
		part: 'form',
		add: ({ values, rules }) => ({ values: { ...values, ItemStackSizeMultiplier: '5' }, rules })
	}
} satisfies Record<
	string,
	{ part: TemplatePart; add: (state: State, classes: GameClasses) => State }
>;
export type ReadyName = keyof typeof READY;
