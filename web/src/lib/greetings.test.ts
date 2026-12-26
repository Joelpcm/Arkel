import { expect, test } from 'vitest';
import { EXAMPLES, fill, inGame, lines } from './greetings';

test('the blanks are filled in either language', () => {
	const values = ['Joel', 'Isla', 'The Island', '3', '2 h'];
	expect(fill('{jugador} {player} en {mapa}, {online}: {otra} {reinicio}', values)).toBe(
		'Joel Joel en The Island, 3: {otra} 2 h'
	);
});

test('the game only takes plain letters', () => {
	expect(inGame('¡Mañana “reinicio” — 5 €!')).toBe('Manana "reinicio" - 5 ?!');
});

test('the examples fit in what the panel admits', () => {
	for (const words of EXAMPLES.flatMap((example) => Object.values(example))) {
		for (const said of [words.first, words.known]) {
			expect(said.length).toBeLessThanOrEqual(8);
			expect(lines(said.join('\n'))).toEqual(said);
			expect(said.every((line) => line.length <= 200)).toBe(true);
			expect(said.join().replaceAll(/\{\w+\}/g, '')).not.toMatch(/[{}]/);
		}
	}
});
