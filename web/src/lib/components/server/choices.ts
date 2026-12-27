import type { Option } from '$lib/components/pick.svelte';
import { language, t } from '$lib/i18n';
import { clockTime, dayName, fromCron } from '$lib/schedule';

/** The usual values plus the current one, in order. */
function withCurrent(values: number[], current: number): number[] {
	return [...new Set([...values, current])].sort((a, b) => a - b);
}

export const playerOptions = (current: number): Option[] =>
	withCurrent([2, 4, 6, 8, 10, 15, 20, 30, 40, 50, 70, 100, 127], current).map((value) => ({
		value: String(value),
		label: String(value)
	}));

export const memoryOptions = (current: number): Option[] =>
	withCurrent([0, ...[12, 14, 16, 20, 24, 32, 48].map((gb) => gb * 1024)], current).map(
		(value) => ({
			value: String(value),
			label: value === 0 ? t('options.no_limit') : `${Math.round(value / 102.4) / 10} GB`
		})
	);

/** "2 cores", from hundredths of a core. */
export function cores(hundredths: number): string {
	const count = hundredths / 100;
	if (count === 1) return t('options.core');
	return t('options.cores', { count: count.toLocaleString(language.current) });
}

/** From one core to all of them, in halves while they are few. */
export const cpuOptions = (current: number, cpus: number): Option[] =>
	withCurrent(
		[
			0,
			100,
			150,
			200,
			300,
			...Array.from({ length: cpus }, (_, index) => (index + 1) * 100)
		].filter((value) => value <= cpus * 100),
		current
	).map((value) => ({
		value: String(value),
		label: value === 0 ? t('options.cpu_all', { count: cpus }) : cores(value)
	}));

/** Start options that make sense to choose from a list. */
export const START_ARGS = [
	'ForceRespawnDinos',
	'ForceAllowCaveFlyers',
	'NoTransferFromFiltering',
	'noundermeshkilling',
	'DisableCustomCosmetics'
] as const;

/** A schedule in words. */
export function whenText(cron: string): string {
	const schedule = fromCron(cron);
	if (!schedule) return cron;
	const { kind, every, hour, minute, days } = schedule;
	if (kind === 'minutes') return t('tasks.on_minutes', { count: every });
	if (kind === 'hourly') {
		const hours = every === 1 ? t('tasks.hour_one') : t('tasks.hours', { count: every });
		return t('tasks.on_hourly', { hours });
	}
	const time = clockTime(hour, minute);
	if (kind === 'daily') return t('tasks.on_daily', { time });
	const names = days.map((day) => dayName(day, language.current));
	const list = new Intl.ListFormat(language.current).format(names);
	return t('tasks.on_weekly', { days: list[0].toUpperCase() + list.slice(1), time });
}

const BACKUPS = ['0 * * * *', '0 */3 * * *', '0 */6 * * *', '0 */12 * * *', '0 5 * * *'];
export const USUAL_BACKUPS = '0 */6 * * *';

/** How often to copy the world, with the current schedule if it is another. */
export const backupOptions = (current = ''): Option[] => [
	{ value: '', label: t('backups.auto_none') },
	...[...new Set([...BACKUPS, current])].filter(Boolean).map((value) => ({
		value,
		label: whenText(value)
	}))
];

export const newBackupTask = (schedule: string) => ({
	action: { kind: 'backup' as const },
	schedule,
	timezone: Intl.DateTimeFormat().resolvedOptions().timeZone,
	enabled: true
});
