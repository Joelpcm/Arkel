import { expect, test } from 'vitest';
import { browserName } from './browser';

test('names browsers that claim to be others', () => {
	const chrome =
		'Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Mobile Safari/537.36';
	expect(browserName(chrome)).toBe('Chrome · Android');
	expect(browserName(`${chrome} Edg/140.0`)).toBe('Edge · Android');
	expect(browserName('curl/8.0')).toBe('curl/8.0');
	expect(browserName('')).toBe('?');
});
