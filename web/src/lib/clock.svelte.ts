/** Current time in seconds, updated every second. */
export const clock = $state({ now: Math.floor(Date.now() / 1000) });

if (typeof window !== 'undefined') {
	setInterval(() => (clock.now = Math.floor(Date.now() / 1000)), 1000);
}
