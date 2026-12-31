import { describe, expect, it } from 'vitest';
import { parse } from './extras';

describe('pasted options', () => {
	it('go to the file of their section', () => {
		const text =
			'[ServerSettings]\r\n; note\nNew = True\n\n[/Script/ShooterGame.ShooterGameMode]\nList[0]=a=b\n';
		expect(parse(text, 'game')).toEqual({
			found: [
				{ file: 'user', key: 'New', value: 'True' },
				{ file: 'game', key: 'List[0]', value: 'a=b' }
			],
			wrong: []
		});
	});

	it('go to the chosen file without a section', () => {
		expect(parse('New=1', 'game').found).toEqual([{ file: 'game', key: 'New', value: '1' }]);
	});

	it('say which lines are not options', () => {
		expect(parse('hello\nNew=\n[SessionSettings]\nPort=1', 'user')).toEqual({
			found: [],
			wrong: [
				{ line: 'hello', why: 'pair' },
				{ line: 'New=', why: 'pair' },
				{ line: '[SessionSettings]', why: 'section' }
			]
		});
	});
});
