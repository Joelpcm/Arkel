/**
 * The schedules the interface offers, to and from the cron expressions the
 * panel stores: every few minutes or hours, every day, or some days of the week.
 */
export interface Schedule {
	kind: 'minutes' | 'hourly' | 'daily' | 'weekly';
	/** One of `EVERY` for `hourly`, or of `EVERY_MINUTES` for `minutes`. */
	every: number;
	hour: number;
	minute: number;
	/** 0 is Sunday. */
	days: number[];
}

/** Those that fit in a day, and in an hour. */
export const EVERY = [1, 2, 3, 4, 6, 8, 12];
export const EVERY_MINUTES = [5, 10, 15, 20, 30];

/** Monday first; 0 is Sunday. */
export const DAYS = [1, 2, 3, 4, 5, 6, 0];

export function toCron({ kind, every, hour, minute, days }: Schedule): string {
	if (kind === 'minutes') return `*/${every} * * * *`;
	if (kind === 'hourly') return `${minute} ${every === 1 ? '*' : `*/${every}`} * * *`;
	return `${minute} ${hour} * * ${kind === 'daily' ? '*' : [...days].sort().join(',')}`;
}

/** `null` for expressions made by other means. */
export function fromCron(cron: string): Schedule | null {
	const base = { every: 6, hour: 5, minute: 0, days: [1] };
	const minutes = Number(/^\*\/(\d+) \* \* \* \*$/.exec(cron)?.[1]);
	if (EVERY_MINUTES.includes(minutes)) return { ...base, kind: 'minutes', every: minutes };
	const hourly = /^(\d+) \*(?:\/(\d+))? \* \* \*$/.exec(cron);
	if (hourly) {
		const every = Number(hourly[2] ?? 1);
		if (!EVERY.includes(every)) return null;
		return { ...base, kind: 'hourly', minute: Number(hourly[1]), every };
	}
	const fixed = /^(\d+) (\d+) \* \* (\*|[0-6](?:,[0-6])*)$/.exec(cron);
	if (!fixed) return null;
	const [minute, hour] = [Number(fixed[1]), Number(fixed[2])];
	if (fixed[3] === '*') return { ...base, kind: 'daily', minute, hour };
	return { ...base, kind: 'weekly', minute, hour, days: fixed[3].split(',').map(Number) };
}

/** Hours between two times, when it is always the same. */
export function hoursBetween(cron: string): number | null {
	const schedule = fromCron(cron);
	if (schedule?.kind === 'hourly') return schedule.every;
	if (schedule?.kind === 'daily') return 24;
	return schedule?.kind === 'minutes' ? schedule.every / 60 : null;
}

/** Name of a day in a language; 0 is Sunday. */
export function dayName(day: number, language: string, style: 'long' | 'short' = 'long'): string {
	// 2023-01-01 was a Sunday.
	return new Date(2023, 0, 1 + day).toLocaleDateString(language, { weekday: style });
}

export const clockTime = (hour: number, minute: number) =>
	`${String(hour).padStart(2, '0')}:${String(minute).padStart(2, '0')}`;

/** A moment as the pickers handle it, in the time of whoever looks. */
export interface Moment {
	/** `2026-12-31` */
	date: string;
	hour: number;
	minute: number;
}

export function toMoment(at: number): Moment {
	const date = new Date(at * 1000);
	const local = new Date(date.getTime() - date.getTimezoneOffset() * 60_000).toISOString();
	return { date: local.slice(0, 10), hour: date.getHours(), minute: date.getMinutes() };
}

export const fromMoment = ({ date, hour, minute }: Moment) =>
	Math.floor(new Date(`${date}T${clockTime(hour, minute)}`).getTime() / 1000);
