import { expect, test } from 'vitest';
import { nextDates, SEASONS, upcoming } from './seasons';

const at = (text: string) => new Date(text).getTime() / 1000;
const [winter, love] = SEASONS;

test('a season that crosses the year is found from both sides', () => {
	const christmas = { start: at('2026-12-22T12:00'), end: at('2027-01-11T12:00') };
	for (const now of ['2026-03-01T00:00', '2026-12-26T00:00', '2027-01-05T00:00']) {
		expect(nextDates(winter, new Date(now))).toEqual(christmas);
	}
	expect(nextDates(winter, new Date('2027-01-12T00:00')).start).toBe(at('2027-12-22T12:00'));
});

test('the next season goes first', () => {
	expect(nextDates(love, new Date('2026-12-26T00:00')).start).toBe(at('2027-02-12T12:00'));
	expect(upcoming(new Date('2026-12-26T00:00')).map((season) => season.id)).toEqual([
		'winter',
		'love',
		'easter',
		'summer',
		'fear',
		'turkey'
	]);
	expect(upcoming(new Date('2026-08-10T00:00'))[0].id).toBe('fear');
});
