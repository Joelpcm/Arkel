import type { Operation, Phase, Server } from '$lib/api/types';
import { t, type Key } from '$lib/i18n';

export const PHASE_COLOR: Record<Phase, { dot: string; text: string }> = {
	running: { dot: 'bg-ok', text: 'text-ok' },
	starting: { dot: 'bg-warn animate-pulse', text: 'text-warn' },
	stopping: { dot: 'bg-warn animate-pulse', text: 'text-warn' },
	crashed: { dot: 'bg-danger', text: 'text-danger' },
	stopped: { dot: 'bg-idle', text: 'text-muted-foreground' }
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
