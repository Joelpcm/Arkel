import { expect, test } from 'vitest';
import { translate } from './tribes';

test('the sentences of the game are translated', () => {
	for (const [english, spanish] of [
		['Joel Tamed a Rex - Lvl 150 (Rex)!', 'Joel ha domado: Rex (nivel 150) (Rex)'],
		['Your Tribe killed Bob - Lvl 5!', 'La tribu ha matado a Bob (nivel 5)'],
		["Bob destroyed your 'Stone Wall'!", 'Bob ha destruido vuestro «Stone Wall»'],
		[
			'Joel with ID 5 was added to the Tribe by Ana with ID 6!',
			'Joel (ID 5) ha entrado en la tribu, por Ana (ID 6)'
		],
		['Something 100% new', 'Something 100% new']
	]) {
		expect(translate(english, 'es')).toBe(spanish);
		expect(translate(english, 'en')).toBe(english);
	}
});
