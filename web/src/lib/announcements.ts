import type { Language } from '$lib/i18n';

export const MOST = { messages: 20, letters: 200 };
export const EVERY = [10, 15, 20, 30, 45, 60, 90, 120];
/** Nobody to say it to: they are for everybody. */
const PLAYER = ['{jugador}', '{player}'];

export type Problem = 'long' | 'player' | null;

export function problem(text: string): Problem {
	if (text.trim().length > MOST.letters) return 'long';
	if (PLAYER.some((blank) => text.includes(blank))) return 'player';
	return null;
}

/** Ready to add, or to change. */
export const EXAMPLES: Record<Language, string>[] = [
	{
		es: 'Únete a nuestro Discord: discord.gg/tu-enlace',
		en: 'Join our Discord: discord.gg/your-link'
	},
	{
		es: 'Recuerda leer las normas: escribe !normas en el chat.',
		en: 'Remember to read the rules: type !rules in the chat.'
	},
	{ es: 'Próximo reinicio en {reinicio}.', en: 'Next restart in {restart}.' },
	{ es: 'Ritmos de {servidor}: {ritmos}.', en: 'Rates on {server}: {rates}.' },
	{
		es: 'Somos {conectados} en {servidor}. ¡Gracias por jugar!',
		en: 'We are {online} on {server}. Thanks for playing!'
	},
	{
		es: '¿Mucha noche? Escribe !dia para votar que se haga de día.',
		en: 'Too dark? Type !day to vote for daytime.'
	}
];
