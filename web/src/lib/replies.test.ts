import { describe, expect, it } from 'vitest';
import { EXAMPLES, problem, word } from './replies';

describe('chat answers', () => {
	const answer = (name: string, text = 'hola') => ({ word: name, text });
	it('compare words as the panel does', () => {
		expect(word(' !Normás ')).toBe('normas');
	});
	it('say what is wrong', () => {
		const all = [answer('normas'), answer('!Normas'), answer('hora'), answer('dos palabras')];
		expect(problem(all[0], all)).toBe('repeated');
		expect(problem(all[2], all)).toBe('own');
		expect(problem(all[3], all)).toBe('word');
		expect(problem(answer('x', '  \n '), [])).toBe('empty');
		expect(problem(answer('x', 'a\nb\nc\nd\ne\nf\ng'), [])).toBe('lines');
		expect(problem(answer('x', 'a'.repeat(201)), [])).toBe('long');
		expect(problem(answer('discord', 'discord.gg/x'), [])).toBeNull();
	});
	it('have good examples', () => {
		for (const example of EXAMPLES) {
			for (const text of Object.values(example.text)) {
				expect(problem({ word: example.word, text: text.join('\n') }, [])).toBeNull();
			}
		}
	});
});
