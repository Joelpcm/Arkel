/**
 * The game writes the tribe log in English, always with the same sentences.
 * These are the ones of its server, with `%` where the names go.
 */
const SENTENCES: [string, string][] = [
	['Your Tribe Tamed %!', 'La tribu ha domado: %'],
	['% of Tribe % Tamed %!', '% de la tribu % ha domado: %'],
	['% Tamed %!', '% ha domado: %'],
	["% claimed your auto-decayed tame '%'!", '% ha reclamado vuestro «%», que había caducado'],
	["% unclaimed '%'!", '% ha soltado a «%»'],
	["% claimed '%'!", '% ha reclamado a «%»'],
	['Your Tribe killed %!', 'La tribu ha matado a %'],
	['Tribemember % was killed by %!', '% ha muerto a manos de %'],
	['Tribemember % was killed!', '% ha muerto'],
	['Your % was killed by %!', 'Vuestro % ha muerto a manos de %'],
	['Your % was killed!', 'Vuestro % ha muerto'],
	['% was killed by %!', '% ha muerto a manos de %'],
	['% was killed!', '% ha muerto'],
	['% starved to death!', '% ha muerto de hambre'],
	["Your '%' was auto-decay destroyed!", 'Vuestro «%» se ha destruido por abandono'],
	["Your '%' was destroyed!", 'Han destruido vuestro «%»'],
	["% destroyed your '%'!", '% ha destruido vuestro «%»'],
	["% destroyed their '%')!", '% ha destruido su «%»'],
	[
		"Anti-meshing destroyed '%' at %!",
		'El juego ha destruido «%» por estar dentro del terreno, en %'
	],
	["World barrier destroyed '%' at %!", 'El límite del mapa ha destruido «%», en %'],
	["% demolished a '%' at %!", '% ha demolido «%», en %'],
	["% demolished a '%'!", '% ha demolido «%»'],
	['% was promoted to a Tribe Admin by %!', '% es ahora administrador de la tribu, por %'],
	['% was promoted to a Tribe Admin!', '% es ahora administrador de la tribu'],
	['% was demoted from Tribe Admin by %!', '% ya no es administrador de la tribu, por %'],
	['% was added to the Tribe by %!', '% ha entrado en la tribu, por %'],
	['% was added to the Tribe!', '% ha entrado en la tribu'],
	['% was removed from the Tribe by %!', '% ha salido de la tribu, por %'],
	['% was removed from the Tribe!', '% ha salido de la tribu'],
	['% tribe with ID % was merged in by %!', 'La tribu % (ID %) se ha unido, por %'],
	['Tribe Owner was changed to %!', 'El dueño de la tribu es ahora %'],
	["% added '%' Tribe to % Alliance!", '% ha añadido la tribu «%» a la alianza %'],
	["% removed '%' Tribe from % Alliance!", '% ha quitado la tribu «%» de la alianza %'],
	['% requested an Alliance with % Tribe.', '% ha pedido una alianza con la tribu %']
];

const patterns = SENTENCES.map(([english, spanish]) => {
	const pieces = english.split('%').map((piece) => piece.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'));
	return [new RegExp(`^${pieces.join('(.+?)')}$`), spanish] as const;
});

/** What it says in a language; as it came when it is not known. */
export function translate(text: string, language: string): string {
	if (language !== 'es') return text;
	for (const [pattern, spanish] of patterns) {
		const found = pattern.exec(text);
		if (!found) continue;
		let index = 1;
		return spanish
			.replace(/%/g, () => found[index++].replace(/^an? (?=\S)/, ''))
			.replace(/ - Lvl (\d+)/g, ' (nivel $1)')
			.replace(/ with (?:ID|id) (\d+)/g, ' (ID $1)');
	}
	return text;
}
