/** Shapes the panel's API answers with. Times are Unix seconds. */

export type Phase = 'stopped' | 'starting' | 'running' | 'stopping' | 'crashed';

export interface Player {
	name: string;
	id: string;
}

export interface Failure {
	reason: 'out_of_memory' | 'not_installed' | 'mods' | 'ended';
	/** Names of the ones that could not be installed. */
	mods: string[];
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
	/** Hundredths of a core, as the use is shown; 0 means no limit. */
	cpu_limit: number;
	battleye: boolean;
	crossplay: boolean;
	auto_start: boolean;
	auto_restart: boolean;
	extra_args: string[];
	cluster: string | null;
	map_mod: number | null;
	mods: number[];
	keep_backups: number;
	language: 'es' | 'en';
	created_at: number;
	phase: Phase;
	started_at: number | null;
	ready_at: number | null;
	saved_at: number | null;
	version: string | null;
	players: Player[];
	cpu: number | null;
	memory: number | null;
	/** Times a second that the game moves the world. */
	fps: number | null;
	needs_restart: boolean;
	/** Names of the active events. */
	events: string[];
	failure: Failure | null;
}

export interface Operation {
	id: string;
	kind: string;
	server: string | null;
	step: string;
	progress: number | null;
	/** When a countdown ends; until then it can be cancelled. */
	until: number | null;
	status: 'running' | 'done' | 'failed' | 'cancelled';
	error: [code: string, message: string] | null;
	started_at: number;
	ended_at: number | null;
}

export interface Game {
	installed: boolean;
	build: string | null;
	latest: string | null;
	checked_at: number | null;
	/** When every file was last checked. */
	verified_at: number | null;
	/** Podman's version, or null when it does not answer. */
	engine: string | null;
	disk_free: number;
	disk: 'fine' | 'low' | 'critical';
	memory_total: number;
	memory_free: number;
	/** Cores the maps can use. */
	cpus: number;
	/** A newer version of Arkel itself. */
	panel: string | null;
}

/** How busy each core of the machine was, in percent. */
export interface CoreSample {
	at: number;
	cores: number[];
}

export interface PanelVersion {
	version: string;
	es: string[];
	en: string[];
}

/** The last thing the panel asked its machine for. */
export interface PanelUpdate {
	want: 'check' | 'install';
	status: 'running' | 'done' | 'failed';
	/** `download`, `build` or `start`; nothing until the machine takes it. */
	step: string | null;
	error: string | null;
	started_at: number;
	at: number;
}

/** What is new in Arkel. */
export interface News {
	version: string;
	/** Whether somebody looks for new versions. */
	watched: boolean;
	checked_at: number | null;
	/** Folder of the source in the machine. */
	source: string | null;
	/** Whether the panel can install them. */
	updates: boolean;
	update: PanelUpdate | null;
	newer: PanelVersion[];
	older: PanelVersion[];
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
	kind: 'bool' | 'number' | 'text' | 'lines';
	file: 'user' | 'game';
	label: { es: string; en: string };
	help?: { es: string; en: string };
	default?: string;
	/** For numbers: what the game takes well. */
	min?: number;
	above?: number;
	max?: number;
	integer?: boolean;
}

/** How players reach each map. */
export interface NetworkWay {
	server: string;
	port: number;
	/** `none`: this machine has the address of the internet itself. */
	router: 'open' | 'closed' | 'unknown' | 'none';
	at: number | null;
}
export interface Network {
	public: string | null;
	gateway: string | null;
	lan: string | null;
	ways: NetworkWay[];
}

/** An option of the game without a place in the forms. */
export interface Extra {
	file: 'user' | 'game';
	key: string;
	/** Nothing takes the line away. */
	value: string | null;
}

/** Averages of an interval; the most players there were at once. */
export interface Usage {
	at: number;
	cpu: number;
	memory: number;
	players: number;
	/** The worst minute. */
	fps: number | null;
}

export interface History {
	from: number;
	to: number;
	/** Seconds between points. */
	step: number;
	points: Usage[];
}

export interface Catalog {
	maps: { id: string; name: string }[];
	settings: Setting[];
}

export interface FileText {
	content: string;
	revision: string;
}

export interface Backup {
	id: string;
	created_at: number;
	reason:
		'manual' | 'scheduled' | 'before_restore' | 'before_update' | 'before_mods' | 'before_verify';
	size: number;
	map: string;
	build: string | null;
	note: string;
	/** Whether the file is on this machine. */
	here: boolean;
	/** Names of the other places that have it. */
	places: string[];
}

/** A character or a tribe inside a backup. */
export interface Person {
	kind: 'player' | 'tribe';
	id: string;
	/** Of the character or the tribe, when the file says it. */
	name: string | null;
	/** Name of the player, when the panel has seen them. */
	player: string | null;
	here: boolean;
}

export interface TwoFactorStart {
	secret: string;
	size: number;
	path: string;
}

/** Secrets arrive empty; sent empty, they stay as they were. */
export type PlaceConfig =
	| { kind: 'folder' }
	| {
			kind: 's3';
			endpoint: string;
			region: string;
			bucket: string;
			access_key: string;
			secret_key: string;
	  }
	| { kind: 'webdav'; url: string; username: string; password: string };

export interface Place {
	id: string;
	name: string;
	place: PlaceConfig;
	enabled: boolean;
	keep: number;
	last_at: number | null;
	last_error: string | null;
	copies: number;
	size: number;
	pending: number;
}

export interface Storage {
	places: Place[];
	folder: { available: boolean; same_disk: boolean };
	panel: { at: number | null; password: boolean };
}

export interface World {
	/** Inside the archive; empty for a lone `.ark`. */
	path: string;
	map: string | null;
	file: string;
	size: number;
	characters: number;
	tribes: number;
}

export interface Upload {
	id: string;
	worlds: World[];
	user_ini: string | null;
	game_ini: string | null;
}

export type Action =
	| { kind: 'backup' | 'start' | 'wipe_dinos' }
	| { kind: 'stop' | 'restart'; minutes: number }
	| { kind: 'message'; text: string }
	| { kind: 'command'; command: string };

export interface Task {
	id: string;
	action: Action;
	schedule: string;
	timezone: string;
	enabled: boolean;
	next_at: number | null;
	last_at: number | null;
	last_status: 'done' | 'failed' | 'skipped' | 'cancelled' | 'missed' | null;
	last_error: string | null;
}

export interface KnownPlayer {
	id: string;
	name: string;
	first_at: number;
	last_at: number;
	/** Seconds. */
	played: number;
	visits: number;
}

export interface PlayerLists {
	known: KnownPlayer[];
	banned: string[];
	allowed: string[];
	admins: string[];
	names: Record<string, string>;
}

export type Effect = 'xp' | 'harvest' | 'taming' | 'breeding';

export interface NewGameEvent {
	name: string;
	/** How many times better each thing is. */
	effects: Partial<Record<Effect, number>>;
	/** Mods that are there only while it lasts. */
	mods: number[];
	/** Whether what they brought stays when it is over. */
	keep: boolean;
	when:
		| {
				kind: 'weekly';
				/** 0 is Sunday; times are minutes of the day. */
				start_day: number;
				start: number;
				end_day: number;
				end: number;
				timezone: string;
		  }
		| { kind: 'once'; start: number; end: number };
	minutes: number;
	enabled: boolean;
}

export interface GameEvent extends NewGameEvent {
	id: string;
	active: boolean;
	/** It has been active at least once. */
	ran: boolean;
	/** In the same order as the mods; the number of the unknown ones. */
	mod_names: string[];
	/** When it starts or, if it is active, when it ends. */
	next_at: number | null;
}

export type NoticeKind =
	'down' | 'update' | 'failed' | 'disk' | 'event' | 'join' | 'leave' | 'chat' | 'weekly' | 'care';

/** What takes the disk, in bytes. */
export interface DiskUsage {
	free: number;
	total: number;
	game: number;
	servers: { server: string; name: string; world: number; mods: number; backups: number }[];
	other: number;
}

export interface PanelSettings {
	updates: {
		auto: boolean;
		minutes: number;
		backup: boolean;
		hour: number | null;
		timezone: string;
		verify: 'never' | 'weekly' | 'monthly';
		verify_after: boolean;
	};
	discord: { configured: boolean; events: NoticeKind[]; language: 'es' | 'en'; timezone: string };
	disk: { warn_gb: number };
	/** Whether there is a CurseForge key. */
	curseforge: boolean;
	/** The page for people without an account. */
	status: { enabled: boolean; servers: string[]; names: boolean; link: string | null };
}

/** What that page tells about a server. */
export interface ShownServer {
	name: string;
	map: string;
	phase: Phase;
	max_players: number;
	online: number;
	players: string[];
	events: string[];
	next: { kind: 'start' | 'stop' | 'restart'; at: number } | null;
}

export interface Cluster {
	id: string;
	name: string;
	created_at: number;
}

export interface Assignment {
	role: string;
	/** Null for the whole panel. */
	server: string | null;
}

export interface Account {
	id: string;
	username: string;
	active: boolean;
	created_at: number;
	last_login_at: number | null;
	two_factor: boolean;
	roles: Assignment[];
}

export interface Invitation {
	id: string;
	/** Who made it. */
	by: string;
	roles: Assignment[];
	created_at: number;
	expires_at: number;
}

/** One of the things that the check-up looks at. */
export interface Check {
	id: string;
	outcome: 'ok' | 'tip' | 'warn' | 'bad';
	/** Which of its texts to show. */
	says: string;
	/** The map it is about. */
	server?: string;
	values: Record<string, string | number>;
}

export interface Role {
	id: string;
	name: string;
	builtin: boolean;
	permissions: string[];
}

export interface Permission {
	name: string;
	/** Whether it can be given for one server only. */
	per_server: boolean;
}

export interface AuditEntry {
	id: number;
	at: number;
	username: string;
	action: string;
	server: string | null;
	detail: string;
}

export interface Session {
	id: string;
	created_at: number;
	client: string;
	current: boolean;
}

export interface ModInfo {
	id: number;
	/** Empty until the game or CurseForge tells it. */
	name: string;
	summary: string;
	author: string;
	url: string | null;
	logo: string | null;
	latest: number | null;
}

export interface ModEntry extends ModInfo {
	/** The map itself comes from this mod. */
	map: boolean;
	installed: boolean;
	outdated: boolean;
}

/** Something of the installed game that the settings can name. */
export interface GameClass {
	class: string;
	name: string;
	es?: string;
	/** Map, expansion or mod it comes from. */
	from: string;
	group?: string;
	/** Name that creatures of the same family share. */
	tag?: string;
	/** Of an item, what the commands that give it ask for. */
	blueprint?: string;
}
export type GameClasses = Partial<
	Record<'engrams' | 'items' | 'creatures' | 'crates' | 'areas', GameClass[]>
>;

/** A player the game has saved, or the panel has seen. */
export interface Member {
	/** EOS id. */
	id: string;
	/** Of the character. */
	name: string | null;
	/** The id the game shows, which some commands ask for. Missing until the game saves them. */
	number: number | null;
	tribe: number | null;
	/** In the game's list of players. */
	player: string | null;
}
export interface Roster {
	players: Member[];
	tribes: { id: number; name: string | null }[];
}

/** Something said in the chat of the game. */
export interface ChatMessage {
	id: number;
	at: number;
	/** Name of the account, or null when the server speaks. */
	player: string | null;
	character: string | null;
	/** Who wrote it from the panel. */
	user: string | null;
	text: string;
}

export type TribeKind = 'tame' | 'death' | 'kill' | 'destroyed' | 'member' | 'other';

export interface TribeEntry {
	id: number;
	at: number;
	tribe_id: string;
	tribe: string;
	/** Day and time in the game. */
	day: number;
	clock: string;
	kind: TribeKind;
	/** As the game writes it, in English. */
	text: string;
}

export interface TribeLog {
	/** The latest first. */
	entries: TribeEntry[];
	more: boolean;
	tribes: { id: string; name: string; entries: number }[];
}

export interface SettingsChange {
	key: string;
	/** For lists, the classes that are different. */
	names?: string[];
	before?: string;
	after?: string;
}

export interface SettingsVersion {
	id: number;
	at: number;
	author: string | null;
	changes: SettingsChange[];
	/** The one before this change. */
	previous: number;
}

/** The views of the settings that a template can hold. */
export type TemplatePart =
	'form' | 'stats' | 'levels' | 'creatures' | 'areas' | 'engrams' | 'items' | 'crates';

export interface Template {
	id: string;
	name: string;
	author: string;
	at: number;
	parts: TemplatePart[];
	settings: Record<string, string>;
	rules: Record<string, string[]>;
}

export interface Species {
	class: string;
	name: string;
	wild: number;
	tamed: number;
	/** Highest level among the wild ones. */
	top: number;
	/** Wild ones in the census it is compared with. */
	before?: number;
}

/** What there is in the saved world of a server. */
export interface Census {
	saved_at: number;
	/** When the one it is compared with was saved. */
	compared: number | null;
	wild: number;
	tamed: number;
	/** Creatures that could not be read. */
	lost: number;
	species: Species[];
	/** The ones there were in the last month. */
	gone: { class: string; name: string; seen_at: number; count: number }[];
}

export interface Creature {
	level: number;
	female: boolean;
	baby: boolean;
	/** Latitude and longitude. */
	at?: [number, number];
	name?: string;
	tribe?: string;
	owner?: string;
}

/** What the panel says when a player comes in. */
/** How a server was played over the last days. */
export interface PlaySummary {
	days: number;
	/** Different players who came. */
	players: number;
	/** Of them, those who came for the first time. */
	new: number;
	seconds: number;
	/** The same number of days just before. */
	seconds_before: number;
	/** Most at the same time, and when it was last so. */
	peak: number;
	peak_at: number | null;
	top: { id: string; name: string; seconds: number }[];
}

/** What the panel answers when a player writes `!word` in the chat. */
export interface Replies {
	enabled: boolean;
	answers: { word: string; lines: string[] }[];
	/** `!dia` and `!noche`. */
	votes: boolean;
	/** Of the players online, the share that must vote, in percent. */
	share: number;
	timezone: string;
}

/** Messages said in turn in the chat while somebody is playing. */
export interface Announcements {
	enabled: boolean;
	/** Minutes between two. */
	every: number;
	messages: string[];
	/** Also in the middle of the screen. */
	big: boolean;
}

/** What the panel does on its own to keep a map healthy. */
export interface Care {
	/** Restart when nobody is in and it has been open `idle_hours`. */
	idle: boolean;
	idle_hours: number;
	/** Restart when it uses more than `memory_gb`. */
	memory: boolean;
	memory_gb: number;
	/** Below `slow_fps` for `slow_minutes`: tell, or restart. */
	slow: boolean;
	slow_fps: number;
	slow_minutes: number;
	slow_restart: boolean;
	/** Players are warned this long before a restart. */
	minutes: number;
}

export interface Greeting {
	enabled: boolean;
	/** A message in each line, for those who come for the first time. */
	new: string[];
	known: string[];
	/** At most once a day for each player. */
	daily: boolean;
	/** Seconds since they come in. */
	delay: number;
}

/** How the panel is reached. */
export interface Connection {
	/** With a certificate of its own, with one it was given, or without. */
	mode: 'made' | 'given' | 'off';
	fingerprint: string;
	/** The given certificate cannot be used. */
	problem: boolean;
	/** Through another program, which takes care of HTTPS. */
	proxied: boolean;
}
