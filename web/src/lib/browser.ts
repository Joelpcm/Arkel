/** "Firefox · Windows", from what a browser says it is. */
export function browserName(client: string): string {
	const find = (table: [RegExp, string][]) => table.find(([pattern]) => pattern.test(client))?.[1];
	const browser = find([
		[/Edg/, 'Edge'],
		[/OPR/, 'Opera'],
		[/Firefox|FxiOS/, 'Firefox'],
		[/Chrome|CriOS/, 'Chrome'],
		[/Safari/, 'Safari']
	]);
	const system = find([
		[/Android/, 'Android'],
		[/iPhone|iPad/, 'iOS'],
		[/Windows/, 'Windows'],
		[/Mac OS/, 'macOS'],
		[/Linux/, 'Linux']
	]);
	return [browser, system].filter(Boolean).join(' · ') || client.slice(0, 40) || '?';
}
