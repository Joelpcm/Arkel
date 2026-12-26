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
