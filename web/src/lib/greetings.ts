import type { Language } from '$lib/i18n';

/** As the game shows what comes from the panel: it only takes plain letters. */
export const inGame = (text: string) =>
	text
		.normalize('NFD')
		.replace(/\p{M}/gu, '')
		.replace(/[“”«»]/g, '"')
		.replace(/[‘’]/g, "'")
		.replace(/[–—]/g, '-')
		.replace(/[¿¡]/g, '')
		.replace(/[^\n -~]/gu, '?');

/** What the panel fills in, as each language writes it. Same order in both. */
export const BLANKS = {
	es: ['{jugador}', '{servidor}', '{mapa}', '{conectados}', '{reinicio}', '{ritmos}'],
	en: ['{player}', '{server}', '{map}', '{online}', '{restart}', '{rates}']
} as const satisfies Record<Language, readonly string[]>;

/** An example of what `{rates}` says, for the previews. */
export const SAMPLE_RATES: Record<Language, string> = {
	es: 'XP x2, recolección x3, doma x5, cría x10',
	en: 'XP x2, harvest x3, taming x5, breeding x10'
};

/** Put the values in, whatever language the blanks are in. */
export function fill(line: string, values: string[]): string {
	return line.replace(/\{\w+\}/g, (blank) => {
		const place = Object.values(BLANKS).map((all) => (all as readonly string[]).indexOf(blank));
		return values[Math.max(...place)] ?? blank;
	});
}

export const lines = (text: string) =>
	text
		.split('\n')
		.map((line) => line.trim())
		.filter(Boolean);

interface Words {
	name: string;
	first: string[];
	known: string[];
}

/** Ready to use, or to change. */
export const EXAMPLES: Record<Language, Words>[] = [
	{
		es: {
			name: 'Un saludo sencillo',
			first: ['¡Bienvenido a {servidor}, {jugador}!', 'Si necesitas algo, pregunta por aquí.'],
			known: ['Hola de nuevo, {jugador}. Conectados: {conectados}.']
		},
		en: {
			name: 'A simple greeting',
			first: ['Welcome to {server}, {player}!', 'If you need anything, just ask here.'],
			known: ['Hello again, {player}. Online: {online}.']
		}
	},
	{
		es: {
			name: 'Normas para PvE',
			first: [
				'¡Bienvenido a {servidor}, {jugador}! Estas son las normas:',
				'1. No construyas encima de recursos, cuevas ni obeliscos.',
				'2. No lleves dinos salvajes a la base de otros.',
				'3. No sueltes ni mates dinos ajenos.',
				'4. Respeto en el chat.'
			],
			known: ['Hola de nuevo, {jugador}. Conectados: {conectados}.']
		},
		en: {
			name: 'Rules for PvE',
			first: [
				'Welcome to {server}, {player}! These are the rules:',
				'1. Do not build on resources, caves or obelisks.',
				'2. Do not bring wild dinos to the base of others.',
				'3. Do not release or kill the dinos of others.',
				'4. Be nice in the chat.'
			],
			known: ['Hello again, {player}. Online: {online}.']
		}
	},
	{
		es: {
			name: 'Normas para PvP',
			first: [
				'¡Bienvenido a {servidor}, {jugador}! Estas son las normas:',
				'1. Prohibidas las trampas y aprovechar fallos del juego.',
				'2. No ataques a quien acaba de empezar.',
				'3. Las cuevas con artefacto no se cierran.',
				'4. Nada de insultos.'
			],
			known: ['Hola de nuevo, {jugador}. Conectados: {conectados}.']
		},
		en: {
			name: 'Rules for PvP',
			first: [
				'Welcome to {server}, {player}! These are the rules:',
				'1. No cheats and no exploiting bugs.',
				'2. Do not attack those who have just started.',
				'3. Artifact caves stay open.',
				'4. No insults.'
			],
			known: ['Hello again, {player}. Online: {online}.']
		}
	},
	{
		es: {
			name: 'Con el próximo reinicio',
			first: ['¡Bienvenido a {servidor}, {jugador}!', 'El mapa se reinicia en {reinicio}.'],
			known: ['Hola, {jugador}. El mapa se reinicia en {reinicio}.']
		},
		en: {
			name: 'With the next restart',
			first: ['Welcome to {server}, {player}!', 'The map restarts in {restart}.'],
			known: ['Hello, {player}. The map restarts in {restart}.']
		}
	}
];
