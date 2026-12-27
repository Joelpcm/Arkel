/** `45 min`, `3 h 20 min`, `27 h`: as the weekly notice says it. */
export function hours(seconds: number): string {
	const minutes = Math.floor(seconds / 60);
	const [whole, rest] = [Math.floor(minutes / 60), minutes % 60];
	if (whole === 0) return `${rest} min`;
	if (whole < 10 && rest > 0) return `${whole} h ${rest} min`;
	return `${whole} h`;
}
