/**
 * The schedules the interface offers, to and from the cron expressions the
 * panel stores: every few hours, every day, or some days of the week.
 */
export interface Schedule {
	kind: 'hourly' | 'daily' | 'weekly';
	/** For `hourly`: 1, 2, 3, 4, 6, 8 or 12, so it fits in a day. */
	every: number;
	hour: number;
	minute: number;
	/** 0 is Sunday. */
	days: number[];
}

export const EVERY = [1, 2, 3, 4, 6, 8, 12];

export function toCron({ kind, every, hour, minute, days }: Schedule): string {
	if (kind === 'hourly') return `${minute} ${every === 1 ? '*' : `*/${every}`} * * *`;
	return `${minute} ${hour} * * ${kind === 'daily' ? '*' : [...days].sort().join(',')}`;
}

/** `null` for expressions made by other means. */
export function fromCron(cron: string): Schedule | null {
	const base = { every: 6, hour: 5, minute: 0, days: [1] };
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

/** Name of a day in a language; 0 is Sunday. */
export function dayName(day: number, language: string, style: 'long' | 'short' = 'long'): string {
	// 2023-01-01 was a Sunday.
	return new Date(2023, 0, 1 + day).toLocaleDateString(language, { weekday: style });
}

export const clockTime = (hour: number, minute: number) =>
	`${String(hour).padStart(2, '0')}:${String(minute).padStart(2, '0')}`;
