import type { Extra } from '$lib/api/types';

export const FILES = { user: 'GameUserSettings.ini', game: 'Game.ini' } as const;
const SECTIONS: Record<string, Extra['file']> = {
	serversettings: 'user',
	'/script/shootergame.shootergamemode': 'game'
};

export interface Pasted {
	found: Extra[];
	/** Lines that cannot go here, and why. */
	wrong: { line: string; why: 'section' | 'pair' }[];
}

/** What a guide says to write, as it is written there. */
export function parse(text: string, file: Extra['file']): Pasted {
	const found: Extra[] = [];
	const wrong: Pasted['wrong'] = [];
	let into: Extra['file'] | null = file;
	for (const raw of text.split(/\r?\n/)) {
		const line = raw.trim();
		if (!line || line.startsWith(';') || line.startsWith('#')) continue;
		const section = /^\[(.*)\]$/.exec(line);
		if (section) {
			into = SECTIONS[section[1].trim().toLowerCase()] ?? null;
			if (!into) wrong.push({ line, why: 'section' });
			continue;
		}
		const [, key, value] = /^([A-Za-z][\w.[\]]*)\s*=\s*(.+)$/.exec(line) ?? [];
		if (!key) wrong.push({ line, why: 'pair' });
		else if (into) found.push({ file: into, key, value });
	}
	return { found, wrong };
}
