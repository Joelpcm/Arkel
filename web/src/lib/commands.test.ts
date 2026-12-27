import { describe, expect, it } from 'vitest';
import { command, COMMANDS, compose, GROUPS, isNoise, readLine, valid } from './commands';

describe('log lines', () => {
	it('lose the repeated time', () => {
		const line = readLine(
			'[2026.12.26-04.15.17:724][  4]2026.12.26_04.15.17: World Save Complete. Took: 0.5'
		);
		expect(line.text).toBe('World Save Complete. Took: 0.5');
		expect(line.time).toMatch(/^\d\d:15:17$/);
		expect(line.level).toBe('event');
	});
	it('are classified', () => {
		expect(readLine('[arkel] starting').level).toBe('panel');
		expect(readLine('LogCFCore: Warning: no library').level).toBe('warning');
		expect(readLine('Joel (Bob): hola').level).toBe('chat');
		expect(isNoise('ServerPerf: fps=25.3')).toBe(true);
	});
});

describe('commands', () => {
	const bob = '0002aabbccddeeff0011223344556677';
	const make = (name: string, values: string[]) => compose(command(name)!, values);

	it('are written with their arguments', () => {
		expect(make('SaveWorld', [])).toBe('SaveWorld');
		expect(make('KickPlayer', [bob])).toBe(`KickPlayer ${bob}`);
		expect(make('ServerChatTo', [bob, 'hola qué tal'])).toBe(`ServerChatTo "${bob}" hola qué tal`);
		const bow =
			'/Game/PrimalEarth/CoreBlueprints/Weapons/PrimalItem_WeaponBow.PrimalItem_WeaponBow';
		expect(make('GiveItemToPlayer', ['123456789', bow, '5', '0', '0'])).toBe(
			`GiveItemToPlayer 123456789 ${bow} 5 0 0`
		);
		expect(make('RenamePlayerId', ['123', 'Bob'])).toBe('RenamePlayerId 123 Bob');
		expect(make('RenameTribeID', ['77', 'Los "ñus" grandes'])).toBe(
			`RenameTribeID 77 "Los 'ñus' grandes"`
		);
		expect(make('SetTimeOfDay', ['08:30'])).toBe('SetTimeOfDay 08:30');
		expect(make('Slomo', ['1.5'])).toBe('Slomo 1.5');
	});

	it('wait until every argument is right', () => {
		expect(make('KickPlayer', [''])).toBeNull();
		expect(make('KickPlayer', ['Bob'])).toBeNull();
		expect(make('KickPlayer', [`${bob}; DoExit`])).toBeNull();
		expect(make('GiveItemToPlayer', ['123', '/Game/A.A', '0', '0', '0'])).toBeNull();
		expect(make('GiveItemToPlayer', ['123', 'Bow', '1', '0', '0'])).toBeNull();
		expect(make('GiveItemToPlayer', ['0', '/Game/A.A', '1', '0', '0'])).toBeNull();
		expect(make('GiveItemToPlayer', ['123', '/Game/A.A', '1', '0', '2'])).toBeNull();
		expect(make('SetTimeOfDay', ['25:00'])).toBeNull();
		expect(make('Slomo', ['0'])).toBeNull();
		expect(make('ServerChat', ['   '])).toBeNull();
	});

	it('stay in one line', () => {
		expect(make('ServerChat', ['hola\nDoExit'])).toBe('ServerChat hola DoExit');
	});

	it('all have a group and start with good values', () => {
		for (const each of COMMANDS) {
			expect(GROUPS).toContain(each.group);
			for (const argument of each.args ?? []) {
				if (argument.start !== undefined) expect(valid(argument, argument.start)).toBe(true);
			}
		}
	});
});
