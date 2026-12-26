import { describe, expect, it } from 'vitest';
import { isNoise, readLine } from './commands';

describe('log lines', () => {
	it('lose the repeated time', () => {
		const line = readLine(
			'[2026.12.26-04.15.17:724][  4]2026.12.26_04.15.17: World Save Complete. Took: 0.5'
		);
		expect(line.text).toBe('World Save Complete. Took: 0.5');
		expect(line.time).toMatch(/^\d\d:15:17$/);
		expect(line.level).toBe('event');
	});
	it('are classified', () => {
		expect(readLine('[arkel] starting').level).toBe('panel');
		expect(readLine('LogCFCore: Warning: no library').level).toBe('warning');
		expect(readLine('Joel (Bob): hola').level).toBe('chat');
		expect(isNoise('ServerPerf: fps=25.3')).toBe(true);
	});
});
