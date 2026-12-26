/** Mistakes worth pointing out in an INI file. */
export interface Warning {
	line: number;
	kind: 'section' | 'pair' | 'repeated';
	key?: string;
}

// Keys that are lists: the game expects them many times.
const LIST =
	/^([+\-!.])|^(Override|Config|Dino|Npc|NPC|PerLevelStats|ExcludeItem|PreventTransfer|LevelExperience|PlayerBase|Harvest\w*Class|TamedDinoClass|DinoClass|ItemStat|EngramEntry|Prevent\w*Class|ActiveMods)/;

export function check(text: string): Warning[] {
	const warnings: Warning[] = [];
	let section: string | null = null;
	let seen = new Set<string>();
	text.split(/\r?\n/).forEach((raw, index) => {
		const line = raw.trim();
		if (!line || line.startsWith(';') || line.startsWith('#')) return;
		if (/^\[.*\]$/.test(line)) {
			section = line;
			seen = new Set();
			return;
		}
		const at = line.indexOf('=');
		if (at <= 0) {
			warnings.push({ line: index + 1, kind: 'pair' });
			return;
		}
		if (section === null) warnings.push({ line: index + 1, kind: 'section' });
		const key = line.slice(0, at).trim();
		const same = key.toLowerCase();
		if (seen.has(same) && !LIST.test(key)) {
			warnings.push({ line: index + 1, kind: 'repeated', key });
		}
		seen.add(same);
	});
	return warnings;
}
