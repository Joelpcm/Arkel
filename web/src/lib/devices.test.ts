import { expect, it } from 'vitest';
import { thisDevice } from './devices';

it('tells the devices apart', () => {
	expect(thisDevice('Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)')).toBe('ios');
	expect(thisDevice('Mozilla/5.0 (Linux; Android 15) Chrome/140')).toBe('android');
	expect(thisDevice('Mozilla/5.0 (Windows NT 10.0; rv:140.0) Firefox/140.0')).toBe('firefox');
	expect(thisDevice('Mozilla/5.0 (Windows NT 10.0) Chrome/140')).toBe('windows');
	expect(thisDevice('Mozilla/5.0 (X11; Linux x86_64) Chrome/140')).toBe('linux');
});
