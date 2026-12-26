/** Console commands worth offering, with their arguments. */
export interface Command {
	name: string;
	/** What to write after the name, or nothing when it runs as it is. */
	argument?: 'text' | 'player' | 'time' | 'id';
}

export const COMMANDS: Command[] = [
	{ name: 'ServerChat', argument: 'text' },
	{ name: 'Broadcast', argument: 'text' },
	{ name: 'ListPlayers' },
	{ name: 'SaveWorld' },
	{ name: 'KickPlayer', argument: 'player' },
	{ name: 'BanPlayer', argument: 'player' },
	{ name: 'UnbanPlayer', argument: 'id' },
	{ name: 'AllowPlayerToJoinNoCheck', argument: 'id' },
	{ name: 'DisallowPlayerToJoinNoCheck', argument: 'id' },
	{ name: 'SetTimeOfDay', argument: 'time' },
	{ name: 'DestroyWildDinos' },
	{ name: 'GetChat' },
	{ name: 'GetGameLog' },
	{ name: 'SetMessageOfTheDay', argument: 'text' },
	{ name: 'ShowMessageOfTheDay' }
];

export type Level = 'error' | 'warning' | 'chat' | 'event' | 'panel' | 'normal';

const NOISE = /^(ServerPerf:|StructureHibernation|Attempted GC|Added Explorer Note)/;

/** Split a line of the game's log into its time, text and importance. */
export function readLine(text: string): { time: string; text: string; level: Level } {
	const match = /^\[(\d{4})\.(\d\d)\.(\d\d)-(\d\d)\.(\d\d)\.(\d\d):\d+\]\[\s*\d+\](.*)$/.exec(text);
	let time = '';
	if (match) {
		const [, year, month, day, hour, minute, second] = match.map(Number);
		time = new Date(Date.UTC(year, month - 1, day, hour, minute, second)).toLocaleTimeString([], {
			hour12: false
		});
		// Game events repeat the time inside the line.
		text = match[7].replace(/^\d{4}\.\d\d\.\d\d_\d\d\.\d\d\.\d\d: /, '');
	}
	return { time, text, level: levelOf(text) };
}

function levelOf(text: string): Level {
	if (/\berror\b|fatal|crash/i.test(text)) return 'error';
	if (/\bwarning\b/i.test(text)) return 'warning';
	if (text.startsWith('[arkel]')) return 'panel';
	if (/^SERVER: |\([^()]*\): /.test(text)) return 'chat';
	if (
		/(joined|left) this ARK|World Save Complete|Tribe |was killed|advertising for join/.test(text)
	) {
		return 'event';
	}
	return 'normal';
}

export const isNoise = (text: string) => NOISE.test(text);
