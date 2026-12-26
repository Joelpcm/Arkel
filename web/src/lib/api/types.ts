/** Shapes the panel's API answers with. Times are Unix seconds. */

export type Phase = 'stopped' | 'starting' | 'running' | 'stopping' | 'crashed';

export interface Player {
	name: string;
	id: string;
}

export interface Failure {
	reason: 'out_of_memory' | 'not_installed' | 'ended';
	exit_code: number;
	at: number;
	retry_at: number | null;
}

export interface Server {
	id: string;
	name: string;
	map: string;
	max_players: number;
	game_port: number;
	rcon_port: number;
	memory_mb: number;
	battleye: boolean;
	crossplay: boolean;
	auto_start: boolean;
	auto_restart: boolean;
	extra_args: string[];
	cluster: string | null;
	mods: number[];
	created_at: number;
	phase: Phase;
	started_at: number | null;
	ready_at: number | null;
	saved_at: number | null;
	version: string | null;
	players: Player[];
	cpu: number | null;
	memory: number | null;
	needs_restart: boolean;
	failure: Failure | null;
}

export interface Operation {
	id: string;
	kind: string;
	server: string | null;
	step: string;
	progress: number | null;
	status: 'running' | 'done' | 'failed';
	error: [code: string, message: string] | null;
	started_at: number;
	ended_at: number | null;
}

export interface Game {
	installed: boolean;
	build: string | null;
	latest: string | null;
	checked_at: number | null;
	/** Podman's version, or null when it does not answer. */
	engine: string | null;
	disk_free: number;
	memory_total: number;
	memory_free: number;
}

export interface Line {
	seq: number;
	text: string;
	/** Written here, not by the game: a command or its answer. */
	kind?: 'in' | 'out';
}

export interface Setting {
	key: string;
	category: string;
	kind: 'bool' | 'number' | 'text';
	file: 'user' | 'game';
	label: { es: string; en: string };
	help?: { es: string; en: string };
	default?: string;
}

export interface Catalog {
	maps: { id: string; name: string }[];
	settings: Setting[];
}

export interface FileText {
	content: string;
	revision: string;
}
