/**
 * Values of ARK's lists, such as `(ClassName="Rex_C",Multiplier=2.0)`.
 * They are read into a tree and written back the same, so that what the
 * panel does not know about survives.
 */
export type Node = string | Entry[];
export interface Entry {
	/** Lists inside a value have no keys. */
	key: string | null;
	value: Node;
}
/** Lines of each key. */
export type Rules = Record<string, string[]>;

/** The lists that each editor changes. */
export const LISTS = {
	levels: ['LevelExperienceRampOverrides', 'OverridePlayerLevelEngramPoints'],
	creatures: [
		'NPCReplacements',
		'PreventDinoTameClassNames',
		'DinoSpawnWeightMultipliers',
		'DinoClassDamageMultipliers',
		'DinoClassResistanceMultipliers',
		'TamedDinoClassDamageMultipliers',
		'TamedDinoClassResistanceMultipliers',
		'TamedDinoClassSpeedMultipliers',
		'TamedDinoClassStaminaMultipliers'
	],
	areas: [
		'ConfigOverrideNPCSpawnEntriesContainer',
		'ConfigAddNPCSpawnEntriesContainer',
		'ConfigSubtractNPCSpawnEntriesContainer'
	],
	engrams: ['OverrideNamedEngramEntries', 'EngramEntryAutoUnlocks'],
	items: [
		'HarvestResourceItemAmountClassMultipliers',
		'ConfigOverrideItemMaxQuantity',
		'ConfigOverrideItemCraftingCosts'
	],
	crates: ['ConfigOverrideSupplyCrateItems']
};
export type ListName = keyof typeof LISTS;
export const listOf = (key: string): ListName | undefined =>
	(Object.keys(LISTS) as ListName[]).find((name) => LISTS[name].includes(key));

export function parse(text: string): Node {
	let at = 0;
	function space() {
		while (/\s/.test(text[at] ?? '')) at++;
	}
	/** Up to a separator that is not between quotes. */
	function word(stops: string): string {
		const start = at;
		let quoted = false;
		while (at < text.length && (quoted || !stops.includes(text[at]))) {
			if (text[at] === '"') quoted = !quoted;
			at++;
		}
		return text.slice(start, at).trim();
	}
	function node(): Node {
		space();
		if (text[at] !== '(') return word(',)');
		at++;
		const entries: Entry[] = [];
		for (;;) {
			space();
			if (at >= text.length) break;
			if (text[at] === ')') {
				at++;
				break;
			}
			if (text[at] === ',') {
				at++;
				continue;
			}
			if (text[at] === '(') {
				entries.push({ key: null, value: node() });
				continue;
			}
			const start = at;
			const key = word('=,)');
			if (text[at] === '=') {
				at++;
				entries.push({ key, value: node() });
			} else {
				entries.push({ key: null, value: text.slice(start, at).trim() });
			}
			space();
		}
		return entries;
	}
	return node();
}

export function write(node: Node): string {
	if (typeof node === 'string') return node;
	const entry = ({ key, value }: Entry) => (key === null ? '' : `${key}=`) + write(value);
	return `(${node.map(entry).join(',')})`;
}

const same = (a: string | null, b: string) => a?.toLowerCase() === b.toLowerCase();

export const get = (node: Node, key: string): Node | undefined =>
	typeof node === 'string' ? undefined : node.find((entry) => same(entry.key, key))?.value;

/** Text of a field, without its quotes. */
export function text(node: Node, key: string): string {
	const value = get(node, key);
	return typeof value === 'string' ? unquote(value) : '';
}
export const unquote = (value: string) => value.replace(/^"(.*)"$/, '$1');
export const quote = (value: string) => `"${value.replace(/["\p{Cc}]/gu, '')}"`;

export const isTrue = (value: string) => ['true', '1'].includes(value.toLowerCase());
export const flag = (value: boolean) => (value ? 'True' : 'False');

/** The things inside a list, such as `ItemSets=((…),(…))`. */
export function items(node: Node, key: string): Node[] {
	const value = get(node, key);
	return typeof value === 'object' ? value.map((entry) => entry.value) : [];
}
export const list = (values: Node[]): Node => values.map((value) => ({ key: null, value }));

/** A copy with a field changed, or removed with an empty value. */
export function put(node: Node, key: string, value: Node | null): Node {
	const entries = typeof node === 'string' ? [] : node;
	if (value === null || value === '') return entries.filter((entry) => !same(entry.key, key));
	return entries.some((entry) => same(entry.key, key))
		? entries.map((entry) => (same(entry.key, key) ? { ...entry, value } : entry))
		: [...entries, { key, value }];
}

export const make = (fields: Record<string, Node>): Node =>
	Object.entries(fields).map(([key, value]) => ({ key, value }));

/** The game names classes with `_C` at the end; people often forget it. */
export const className = (value: string) => {
	const name = value.trim().replace(/["'\s,()=]/g, '');
	return !name || name.endsWith('_C') ? name : `${name}_C`;
};

/** Lines of a key by the class they are about; the last one wins. */
export function byClass(lines: string[] | undefined, field: string): Map<string, Node> {
	const found = new Map<string, Node>();
	for (const line of lines ?? []) {
		const node = parse(line);
		const name = typeof node === 'string' ? unquote(node) : text(node, field);
		if (name) found.set(name, node);
	}
	return found;
}

/**
 * Lines with the ones of some classes changed, or removed with `null`. The
 * others stay as they are and where they are.
 */
export function changeAll(
	lines: string[] | undefined,
	field: string,
	nodes: Map<string, Node | null>
): string[] {
	const result: string[] = [];
	const done = new Set<string>();
	for (const line of lines ?? []) {
		const old = parse(line);
		const name = typeof old === 'string' ? unquote(old) : text(old, field);
		const node = nodes.get(name);
		if (node === undefined) result.push(line);
		else if (node !== null && !done.has(name)) result.push(write(node));
		if (node !== undefined) done.add(name);
	}
	for (const [name, node] of nodes) {
		if (node !== null && !done.has(name)) result.push(write(node));
	}
	return result;
}
export const change = (
	lines: string[] | undefined,
	field: string,
	name: string,
	node: Node | null
): string[] => changeAll(lines, field, new Map([[name, node]]));

/** What a list has that another has not, by key; empty for the ones to remove. */
export function difference(before: Rules, after: Rules): Rules {
	const changes: Rules = {};
	for (const key of new Set([...Object.keys(before), ...Object.keys(after)])) {
		const [old, now] = [before[key] ?? [], after[key] ?? []];
		if (old.length !== now.length || old.some((line, index) => line !== now[index])) {
			changes[key] = now;
		}
	}
	return changes;
}

/** Experience of each level as `ExperiencePointsForLevel[0]=1`. */
export const readRamp = (line: string): number[] => {
	const node = parse(line);
	if (typeof node === 'string') return [];
	const levels: number[] = [];
	for (const { key, value } of node) {
		const index = /\[(\d+)\]$/.exec(key ?? '')?.[1];
		if (index && Number(index) < 5000) levels[Number(index)] = Number(value) || 0;
	}
	return Array.from(levels, (points) => points ?? 0);
};
export const writeRamp = (levels: number[]): string =>
	`(${levels.map((points, level) => `ExperiencePointsForLevel[${level}]=${points}`).join(',')})`;

/** Total experience for each level, growing from `first` to `last`. */
export function curve(levels: number, first: number, last: number, bend: number): number[] {
	let before = 0;
	return Array.from({ length: levels }, (_, index) => {
		const part = levels > 1 ? index / (levels - 1) : 1;
		// Each level needs more than the one before, or the game skips it.
		before = Math.max(before + 1, Math.round(first + (last - first) * part ** bend));
		return before;
	});
}

/** The last level that gets each number of engram points in the game. */
const ENGRAM_POINTS = [
	[1, 0],
	[9, 8],
	[19, 12],
	[29, 16],
	[39, 20],
	[49, 24],
	[59, 28],
	[72, 40],
	[86, 50],
	[98, 60],
	[116, 70],
	[140, 80],
	[155, 90]
];
/** Engram points the game gives for reaching a level. */
export const engramPoints = (level: number): number =>
	ENGRAM_POINTS.find(([last]) => level <= last)?.[1] ?? 100;

/** A copy of a list with one of its things changed, or removed with `null`. */
export const replaceAt = (nodes: Node[], index: number, node: Node | null): Node[] =>
	nodes.flatMap((old, at) => (at !== index ? [old] : node === null ? [] : [node]));

/** `0.25` as `25`, and back. */
export const toPercent = (value: string) =>
	value !== '' && Number.isFinite(+value) ? String(+(+value * 100).toFixed(4)) : '';
export const fromPercent = (value: string) =>
	value === '' ? '' : String(+(+value / 100).toFixed(6));

// ------------------------------------------------------------ Spawn areas

const LIMITS = 'NPCSpawnLimits';
const LIMIT = 'MaxPercentageOfDesiredNumToAllow';

/** Creatures of a spawn area, without repeating them. */
export const creaturesOf = (area: Node): string[] => [
	...new Set(
		items(area, 'NPCSpawnEntries').flatMap((group) =>
			items(group, 'NPCsToSpawnStrings').map((name) => unquote(write(name)))
		)
	)
];

export const limitOf = (area: Node, name: string): string =>
	text(items(area, LIMITS).find((limit) => text(limit, 'NPCClassString') === name) ?? '', LIMIT);

/**
 * Put the groups of an area. Each creature needs its limit: the ones that
 * are new get a tenth of the area, and the ones that are gone lose theirs.
 */
export function putGroups(area: Node, groups: Node[], limits = true): Node {
	const next = put(area, 'NPCSpawnEntries', list(groups));
	const old = items(area, LIMITS);
	return put(
		next,
		LIMITS,
		list(
			creaturesOf(next).map(
				(name) =>
					old.find((limit) => text(limit, 'NPCClassString') === name) ??
					make({ NPCClassString: quote(name), ...(limits ? { [LIMIT]: '0.1' } : {}) })
			)
		)
	);
}

export function putLimit(area: Node, name: string, value: string): Node {
	const change = (limit: Node) =>
		text(limit, 'NPCClassString') === name ? put(limit, LIMIT, value) : limit;
	return put(area, LIMITS, list(items(area, LIMITS).map(change)));
}
