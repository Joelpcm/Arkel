import type { Language } from '$lib/i18n';
import { lines } from '$lib/greetings';

/** What the panel answers on its own, in both languages. */
export const OWN = ['ayuda', 'help', 'hora', 'time', 'dia', 'day', 'noche', 'night'];
export const MOST = { answers: 20, lines: 6, letters: 200 };

export interface Answer {
	word: string;
	/** One message in each line. */
	text: string;
}

/** `!Normás` is `normas`, as the panel compares them. */
export const word = (text: string) =>
	text.trim().replace(/^!+/, '').normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

export type Problem = 'word' | 'repeated' | 'own' | 'empty' | 'lines' | 'long' | null;

/** What is wrong with an answer, among all of them. */
export function problem(answer: Answer, all: Answer[]): Problem {
	const name = word(answer.word);
	if (!/^[a-z0-9]{1,20}$/.test(name)) return 'word';
	if (OWN.includes(name)) return 'own';
	if (all.filter((other) => word(other.word) === name).length > 1) return 'repeated';
	const said = lines(answer.text);
	if (said.length === 0) return 'empty';
	if (said.length > MOST.lines) return 'lines';
	if (said.some((line) => line.length > MOST.letters)) return 'long';
	return null;
}

/** Ready to add, or to change. */
export const EXAMPLES: { word: string; text: Record<Language, string[]> }[] = [
	{
		word: 'normas',
		text: {
			es: [
				'1. No construyas encima de recursos, cuevas ni obeliscos.',
				'2. No lleves dinos salvajes a la base de otros.',
				'3. Respeto en el chat.'
			],
			en: [
				'1. Do not build on resources, caves or obelisks.',
				'2. Do not bring wild dinos to the base of others.',
				'3. Be nice in the chat.'
			]
		}
	},
	{
		word: 'discord',
		text: {
			es: ['Únete a nuestro Discord: discord.gg/tu-enlace'],
			en: ['Join our Discord: discord.gg/your-link']
		}
	},
	{
		word: 'reinicio',
		text: {
			es: ['Próximo reinicio en {reinicio}.'],
			en: ['Next restart in {restart}.']
		}
	},
	{
		word: 'rates',
		text: { es: ['Ritmos de {servidor}: {ritmos}.'], en: ['Rates on {server}: {rates}.'] }
	},
	{
		word: 'web',
		text: { es: ['Nuestra web: https://…'], en: ['Our website: https://…'] }
	}
];
