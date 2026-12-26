import { language, t } from '$lib/i18n';

const number = (value: number, digits: number) =>
	value.toLocaleString(language.current, { maximumFractionDigits: digits });

/** "1.234", as each language writes it. */
export const count = (value: number) => number(value, 0);

export function bytes(value: number): string {
	const units = ['B', 'KB', 'MB', 'GB', 'TB'];
	let unit = 0;
	while (value >= 1024 && unit < units.length - 1) {
		value /= 1024;
		unit++;
	}
	return `${number(value, value < 10 ? 1 : 0)} ${units[unit]}`;
}

export function percent(value: number): string {
	return `${number(value, value < 10 ? 1 : 0)} %`;
}

/** "3 h 20 min", from seconds. */
export function duration(seconds: number): string {
	seconds = Math.max(0, Math.round(seconds));
	if (seconds < 60) return `${seconds} s`;
	const minutes = Math.floor(seconds / 60);
	if (minutes < 60) return `${minutes} min`;
	const hours = Math.floor(minutes / 60);
	if (hours < 24) return `${hours} h ${minutes % 60} min`;
	return `${Math.floor(hours / 24)} d ${hours % 24} h`;
}

export function date(at: number): string {
	return new Date(at * 1000).toLocaleString(language.current, {
		dateStyle: 'medium',
		timeStyle: 'short'
	});
}

export function ago(at: number, now: number): string {
	const seconds = now - at;
	if (seconds < 60) return t('time.now');
	return t('time.ago', { time: duration(seconds) });
}

/** "26 de diciembre", with the year when it is another one. */
export function day(at: number): string {
	const when = new Date(at * 1000);
	return when.toLocaleDateString(language.current, {
		day: 'numeric',
		month: 'long',
		...(when.getFullYear() !== new Date().getFullYear() && { year: 'numeric' })
	});
}

export function time(at: number): string {
	return new Date(at * 1000).toLocaleTimeString(language.current, { timeStyle: 'short' });
}
