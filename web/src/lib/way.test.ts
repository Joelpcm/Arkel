import { describe, expect, it } from 'vitest';
import type { Network, NetworkWay } from './api/types';
import { steps, weakest } from './way';

const network = (
	router: NetworkWay['router'],
	address: string | null = '203.0.113.5'
): Network => ({
	public: address,
	gateway: '192.168.1.1',
	lan: '192.168.1.96',
	ways: [{ server: 'a', port: 7779, router, at: 1 }]
});
const tones = (...args: Parameters<typeof steps>) =>
	steps(...args).map((step) => `${step.name}:${step.tone}`);

describe('the way to a map', () => {
	it('crosses the router only from outside', () => {
		expect(tones(network('closed'), 'a', 'running', true)).toEqual([
			'player:ok',
			'internet:ok',
			'router:bad',
			'machine:ok',
			'map:ok'
		]);
		expect(tones(network('closed'), 'a', 'running', false)).toEqual([
			'player:ok',
			'machine:ok',
			'map:ok'
		]);
		expect(tones(network('none'), 'a', 'running', true)).not.toContain('router:unknown');
	});

	it('does not say that all is fine when it is not known', () => {
		expect(tones(network('unknown', null), 'a', 'starting', true)).toEqual([
			'player:ok',
			'internet:unknown',
			'router:unknown',
			'machine:ok',
			'map:wait'
		]);
		expect(tones(network('open'), 'other', 'running', true)).toContain('router:unknown');
	});

	it('points at where it breaks', () => {
		const at = (router: NetworkWay['router'], phase: 'running' | 'stopped') =>
			weakest(steps(network(router), 'a', phase, true));
		expect(at('closed', 'stopped')).toBe('router');
		expect(at('unknown', 'stopped')).toBe('map');
		expect(at('unknown', 'running')).toBe('router');
		expect(at('open', 'running')).toBe('map');
	});
});
