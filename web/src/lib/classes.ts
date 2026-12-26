import type { GameClass, GameClasses } from '$lib/api/types';
import { language } from '$lib/i18n';
import type { Rules } from '$lib/rules';
import type { Values } from '$lib/presets';

/** What every editor of lists receives. */
export interface Editor {
	rules: Rules;
	values: Values;
	classes: GameClasses;
	disabled: boolean;
	onrules: (key: string, lines: string[]) => void;
	onchange: (key: string, value: string) => void;
}

export const plain = (text: string) => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

/** Name to show; the ones without a translation keep the game's. */
export const label = (item: GameClass) => (language.current === 'es' && item.es) || item.name;

/** For something that is in the files but not in the installed game. */
export const unknown = (name: string): GameClass => ({
	class: name,
	name: name.replace(/_C$/, ''),
	from: ''
});

export const find = (list: GameClass[] | undefined, name: string): GameClass =>
	list?.find((item) => item.class === name) ?? unknown(name);

/** What people change most, in the order they look for it. Without `_C`. */
const COMMON = {
	creatures: names(
		'_Character_BP',
		'Rex Gigant Carcha Spino Therizino Yutyrannus Carno Allo Raptor Dilo Dodo Trike Stego Para Ankylo Doed Mammoth Beaver Sauropod Paracer Argent Ptero Quetz Tapejara Griffin Rhynio Direwolf Saber Direbear Megatherium Daeodon Thylacoleo Troodon Megalodon Mosa Plesiosaur Titanosaur'
	),
	engrams: names(
		'EngramEntry_',
		'Forge IndustrialForge Fabricator PowerGenerator TekGenerator IndustrialCookingPot Turret HeavyTurret TurretTek RocketTurret MachinedRifle RocketLauncher WeaponC4 Saddle_Rex TekRexSaddle MetalFloor MetalWall MetalCeiling MetalDoor MetalShirt MetalPick MetalHatchet TekReplicator TekTeleporter'
	),
	items: names(
		'PrimalItemResource_',
		'Wood Stone Thatch Fibers Flint Hide Metal MetalIngot Chitin Keratin ChitinPaste Crystal Obsidian Oil Silicon Gasoline Charcoal Sparkpowder Gunpowder Electronics Polymer Polymer_Organic BlackPearl Pelt RareFlower RareMushroom Element ElementShard'
	),
	crates: names(
		'SupplyCrate_',
		'Level03 Level15 Level25 Level35 Level45 Level60 Level03_Double Level15_Double Level25_Double Level35_Double Level45_Double Level60_Double Cave_QualityTier1 Cave_QualityTier2 Cave_QualityTier3 Cave_QualityTier4 SwampCaveTier1 SwampCaveTier2 SwampCaveTier3 IceCaveTier1 IceCaveTier2 IceCaveTier3 UnderwaterCaveTier1 UnderwaterCaveTier2 UnderwaterCaveTier3 OceanInstant'
	),
	areas: names(
		'DinoSpawnEntries',
		'Beach Grassland Jungle Mountain Redwoods Snow Swamp _ShallowWater _DeepWater _DarkWater _InlandWater _Ocean IceCave SwampCave CaveLava'
	)
};

/** A piece that starts with `_` goes after each name; any other, before. */
function names(piece: string, list: string): Map<string, number> {
	const after = piece.startsWith('_');
	return new Map(
		list.split(' ').map((name, place) => [after ? `${name}${piece}_C` : `${piece}${name}_C`, place])
	);
}

export type Kind = keyof typeof COMMON;
export type Part = 'changed' | 'common' | 'map' | 'rest';

/** In parts, so that what matters comes first; the empty ones do not appear. */
export function arrange(
	list: GameClass[],
	kind: Kind,
	changed: Set<string>,
	map: string
): { part: Part; items: GameClass[] }[] {
	const places = COMMON[kind];
	const parts: Record<Part, GameClass[]> = { changed: [], common: [], map: [], rest: [] };
	for (const item of list) {
		if (changed.has(item.class)) parts.changed.push(item);
		else if (places.has(item.class)) parts.common.push(item);
		else if (item.from.startsWith(map)) parts.map.push(item);
		else parts.rest.push(item);
	}
	parts.common.sort((a, b) => places.get(a.class)! - places.get(b.class)!);
	for (const part of ['changed', 'map', 'rest'] as const) {
		parts[part].sort((a, b) => label(a).localeCompare(label(b)));
	}
	return (Object.keys(parts) as Part[])
		.filter((part) => parts[part].length > 0)
		.map((part) => ({ part, items: parts[part] }));
}

/** The ones that have every word, in either language or in their class. */
export function search(list: GameClass[], query: string): GameClass[] {
	const words = plain(query).split(/\s+/).filter(Boolean);
	if (words.length === 0) return list;
	const found = list.filter((item) => {
		const text = plain(`${item.name} ${item.es ?? ''} ${item.class} ${item.from}`);
		return words.every((word) => text.includes(word));
	});
	// First what is called like that.
	const start = plain(query).trim();
	const first = (item: GameClass) =>
		plain(item.name).startsWith(start) || plain(item.es ?? '').startsWith(start) ? 0 : 1;
	return found.sort((a, b) => first(a) - first(b));
}
