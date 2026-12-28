/** Where the certificate of the panel can be installed. */
export const DEVICES = ['windows', 'mac', 'ios', 'android', 'linux', 'firefox'] as const;
export type Device = (typeof DEVICES)[number];

export function thisDevice(agent: string): Device {
	if (/iPhone|iPad/.test(agent)) return 'ios';
	if (/Android/.test(agent)) return 'android';
	// It has a list of its own, whatever the system.
	if (/Firefox/.test(agent)) return 'firefox';
	if (/Mac/.test(agent)) return 'mac';
	return /Windows/.test(agent) ? 'windows' : 'linux';
}
