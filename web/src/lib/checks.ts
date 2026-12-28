import type { Check } from '$lib/api/types';
import { bytes, duration } from '$lib/format';
import { maybe } from '$lib/i18n';

const ORDER = { bad: 0, warn: 1, tip: 2, ok: 3 };

/** The worst first; otherwise in the order of the panel. */
export const byWorst = (checks: Check[]) =>
	[...checks].sort((a, b) => ORDER[a.outcome] - ORDER[b.outcome]);

/** One that only the browser can know. */
export function connection(protocol: string, host: string): Check[] {
	const safe = protocol === 'https:' || ['localhost', '127.0.0.1', '[::1]'].includes(host);
	return [
		{ id: 'https', outcome: safe ? 'ok' : 'tip', says: safe ? 'fine' : 'missing', values: {} }
	];
}

/** The words of a check: what was seen and, if there is something to do, how. */
export function words({ id, says, values }: Check): { text: string; fix?: string } {
	const shown = Object.fromEntries(
		Object.entries(values).map(([name, value]) => {
			if (name === 'free' || name === 'total') return [name, bytes(Number(value))];
			if (name === 'seconds') return [name, duration(Number(value))];
			return [name, String(value)];
		})
	);
	const fill = (text?: string) =>
		text?.replace(/\{(\w+)\}/g, (whole, name) => shown[name] ?? whole);
	return {
		text: fill(maybe(`check.${id}.${says}`)) ?? `${id}: ${says}`,
		fix: fill(maybe(`check.${id}.${says}.fix`))
	};
}
