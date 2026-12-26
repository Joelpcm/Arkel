import type { Operation, Phase, Server } from '$lib/api/types';
import { t, type Key } from '$lib/i18n';

export const PHASE_COLOR: Record<Phase, { dot: string; badge: string; line: string }> = {
	running: {
		dot: 'bg-green-500',
		badge: 'bg-green-500/10 text-green-600 dark:text-green-500 border-green-500/30',
		line: 'via-green-500/50'
	},
	starting: {
		dot: 'bg-amber-500 animate-pulse',
		badge: 'bg-amber-500/10 text-amber-600 dark:text-amber-500 border-amber-500/30',
		line: 'via-amber-500/50'
	},
	stopping: {
		dot: 'bg-amber-500 animate-pulse',
		badge: 'bg-amber-500/10 text-amber-600 dark:text-amber-500 border-amber-500/30',
		line: 'via-amber-500/50'
	},
	crashed: {
		dot: 'bg-red-500',
		badge: 'bg-red-500/10 text-red-600 dark:text-red-500 border-red-500/30',
		line: 'via-red-500/50'
	},
	stopped: {
		dot: 'bg-gray-400',
		badge: 'bg-muted text-muted-foreground border-border',
		line: 'via-gray-500/30'
	}
};

export const phaseName = (phase: Phase) => t(`phase.${phase}` as Key);

/** Whether an operation is heavier than starting or stopping. */
export const showsProgress = (operation?: Operation) =>
	!!operation && !['launch', 'prepare', 'stop'].includes(operation.step);

/** Why the map stopped, in words. */
export function failureText(server: Server, now: number): string {
	const failure = server.failure;
	if (!failure) return '';
	const why = t(`failure.${failure.reason}` as Key, {
		code: failure.exit_code,
		mods: failure.mods.join(', ')
	});
	const next =
		failure.retry_at === null
			? t('failure.gave_up')
			: t('failure.retry', { seconds: Math.max(0, failure.retry_at - now) });
	return `${why} ${next}`;
}
