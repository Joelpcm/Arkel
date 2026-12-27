/** What an argument asks for, and so how it is asked. */
export type Kind =
	/** The rest of the line, as it is. */
	| 'text'
	/** One word, or several between quotes. */
	| 'name'
	/** EOS id of a player: chosen from those known, or written. */
	| 'player'
	/** What the game shows as the id of a player: a number it saves with the character. */
	| 'number'
	| 'tribe'
	/** The path of an item. */
	| 'item'
	/** The class of a creature. */
	| 'creature'
	| 'whole'
	| 'decimal'
	/** 1 or 0. */
	| 'yes'
	/** `08:00`. */
	| 'time';

export interface Argument {
	/** For its name: `argument.<key>`. */
	key: string;
	kind: Kind;
	/** What it starts with. */
	start?: string;
	min?: number;
	max?: number;
	/** Some commands want it between quotes. */
	quoted?: boolean;
}

export const GROUPS = ['chat', 'players', 'tribes', 'world', 'info'] as const;
export type Group = (typeof GROUPS)[number];

/** Console commands worth offering, with their arguments. */
export interface Command {
	name: string;
	group: Group;
	args?: Argument[];
	/** Cannot be undone: it asks before. */
	danger?: boolean;
}

const text: Argument = { key: 'text', kind: 'text' };
const player: Argument = { key: 'player', kind: 'player' };
const number: Argument = { key: 'player', kind: 'number' };
const tribe: Argument = { key: 'tribe', kind: 'tribe' };
const yes = (key: string, start = '1'): Argument => ({ key, kind: 'yes', start });

export const COMMANDS: Command[] = [
	{ name: 'ServerChat', group: 'chat', args: [text] },
	{ name: 'Broadcast', group: 'chat', args: [text] },
	{ name: 'ServerChatTo', group: 'chat', args: [{ ...player, quoted: true }, text] },
	{ name: 'SetMessageOfTheDay', group: 'chat', args: [text] },
	{ name: 'ShowMessageOfTheDay', group: 'chat' },
	{ name: 'KickPlayer', group: 'players', args: [player] },
	{ name: 'BanPlayer', group: 'players', args: [player], danger: true },
	{ name: 'UnbanPlayer', group: 'players', args: [player] },
	{ name: 'AllowPlayerToJoinNoCheck', group: 'players', args: [player] },
	{ name: 'DisallowPlayerToJoinNoCheck', group: 'players', args: [player] },
	{
		name: 'GiveItemToPlayer',
		group: 'players',
		args: [
			number,
			{ key: 'item', kind: 'item' },
			{ key: 'quantity', kind: 'whole', start: '1', min: 1, max: 10000 },
			{ key: 'quality', kind: 'decimal', start: '0', min: 0, max: 100 },
			yes('blueprint', '0')
		]
	},
	{
		name: 'GiveExpToPlayer',
		group: 'players',
		args: [
			number,
			{ key: 'experience', kind: 'whole', start: '1000', min: 1, max: 100000000 },
			yes('tribe_share', '0'),
			yes('no_sharing', '0')
		]
	},
	{ name: 'GiveCreativeModeToPlayer', group: 'players', args: [number] },
	{ name: 'RenamePlayerId', group: 'players', args: [number, { key: 'name', kind: 'name' }] },
	{
		name: 'ClearPlayerInventory',
		group: 'players',
		args: [number, yes('inventory'), yes('slots'), yes('equipped')],
		danger: true
	},
	{ name: 'KillPlayer', group: 'players', args: [number], danger: true },
	{ name: 'RenameTribeID', group: 'tribes', args: [tribe, { key: 'name', kind: 'name' }] },
	{ name: 'GetTribeIdPlayerList', group: 'tribes', args: [tribe] },
	{ name: 'DestroyTribeIdDinos', group: 'tribes', args: [tribe], danger: true },
	{ name: 'DestroyTribeIdStructures', group: 'tribes', args: [tribe], danger: true },
	{ name: 'DestroyTribeIdPlayers', group: 'tribes', args: [tribe], danger: true },
	{ name: 'DestroyTribeId', group: 'tribes', args: [tribe], danger: true },
	{ name: 'SaveWorld', group: 'world' },
	{ name: 'SetTimeOfDay', group: 'world', args: [{ key: 'time', kind: 'time', start: '08:00' }] },
	{
		name: 'Slomo',
		group: 'world',
		args: [{ key: 'speed', kind: 'decimal', start: '1', min: 0.1, max: 10 }]
	},
	{ name: 'DestroyWildDinos', group: 'world', danger: true },
	{
		name: 'DestroyAll',
		group: 'world',
		args: [{ key: 'creature', kind: 'creature' }],
		danger: true
	},
	{ name: 'ListPlayers', group: 'info' },
	{ name: 'GetChat', group: 'info' },
	{ name: 'GetGameLog', group: 'info' }
];

export const command = (name: string) => COMMANDS.find((command) => command.name === name);

const EOS = /^[0-9a-f]{32}$/;

/** Whether a value is good for its argument. Empty is never good. */
export function valid(argument: Argument, value: string): boolean {
	value = value.trim();
	if (!value) return false;
	switch (argument.kind) {
		case 'player':
			return EOS.test(value);
		case 'number':
		case 'tribe':
			return /^[1-9]\d{0,19}$/.test(value);
		case 'item':
			return /^\/[\w/.-]+$/.test(value);
		case 'creature':
			return /^\w+$/.test(value);
		case 'whole':
		case 'decimal': {
			const pattern = argument.kind === 'whole' ? /^-?\d+$/ : /^-?\d+(\.\d+)?$/;
			const amount = Number(value);
			return (
				pattern.test(value) &&
				(argument.min === undefined || amount >= argument.min) &&
				(argument.max === undefined || amount <= argument.max)
			);
		}
		case 'yes':
			return value === '0' || value === '1';
		case 'time':
			return /^([01]\d|2[0-3]):[0-5]\d$/.test(value);
		case 'name':
		case 'text':
			return true;
	}
}

/** The line to send, or null while something is missing or wrong. */
export function compose(command: Command, values: string[]): string | null {
	const parts = [command.name];
	for (const [index, argument] of (command.args ?? []).entries()) {
		// One line: anything else would be a second command.
		let value = (values[index] ?? '').replace(/[\r\n]+/g, ' ').trim();
		if (!valid(argument, value)) return null;
		if (argument.kind === 'name') {
			value = value.replaceAll('"', "'");
			if (/\s/.test(value)) value = `"${value}"`;
		}
		parts.push(argument.quoted ? `"${value}"` : value);
	}
	return parts.join(' ');
}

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
