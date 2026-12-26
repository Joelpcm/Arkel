import { expect, test } from 'vitest';
import { dayName, fromCron, fromMoment, toCron, toMoment } from './schedule';

test('schedules survive the round trip', () => {
	for (const cron of [
		'*/15 * * * *',
		'0 * * * *',
		'30 */6 * * *',
		'15 5 * * *',
		'0 22 * * 0,5,6'
	]) {
		expect(toCron(fromCron(cron)!)).toBe(cron);
	}
});

test('moments survive the round trip', () => {
	for (const at of [1_798_258_500, 1_782_000_000]) expect(fromMoment(toMoment(at))).toBe(at);
});

test('other expressions are left alone', () => {
	for (const cron of ['*/7 * * * *', '0 */5 * * *', '0 0 1 * *', '0 0 * * 1-5']) {
		expect(fromCron(cron)).toBeNull();
	}
});

test('days start on Sunday', () => {
	expect(dayName(0, 'en')).toBe('Sunday');
	expect(dayName(5, 'es')).toBe('viernes');
});
