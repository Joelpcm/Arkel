import { signedIn, type User } from '$lib/auth.svelte';
import { toast } from 'svelte-sonner';
import { api } from '$lib/api/client';
import type {
	Catalog,
	ChatMessage,
	Cluster,
	CoreSample,
	Game,
	Line,
	Operation,
	Server
} from '$lib/api/types';
import { KEEP } from '$lib/cores';
import { t, maybe } from '$lib/i18n';

const LINES = 3000;

/** The panel's state, kept up to date through a WebSocket. */
export const live = $state<{
	/** False until the first snapshot arrives. */
	ready: boolean;
	connected: boolean;
	servers: Server[];
	operations: Operation[];
	game: Game | null;
	clusters: Cluster[];
	/** The last minutes of the cores of the machine. */
	cores: CoreSample[];
}>({
	ready: false,
	connected: false,
	servers: [],
	operations: [],
	game: null,
	clusters: [],
	cores: []
});

/** Lines of the console being watched. */
export const consoleLines = $state<{ server: string | null; lines: Line[] }>({
	server: null,
	lines: []
});

/** What players said while nobody was looking at the chat of their server. */
export const unread = $state<Record<string, number>>({});
let reading: { server: string; tell: (message: ChatMessage) => void } | null = null;

/** Be told of each new message of a server. Returns how to stop. */
export function readChat(server: string, tell: (message: ChatMessage) => void) {
	const mine = { server, tell };
	reading = mine;
	unread[server] = 0;
	return () => {
		if (reading === mine) reading = null;
	};
}

type Message =
	| {
			type: 'snapshot';
			data: Pick<typeof live, 'servers' | 'operations' | 'game' | 'clusters' | 'cores'> & {
				user: User;
			};
	  }
	| { type: 'server'; data: Server }
	| { type: 'removed'; data: string }
	| { type: 'operation'; data: Operation }
	| { type: 'game'; data: Game }
	| { type: 'clusters'; data: Cluster[] }
	| { type: 'console'; data: { server: string; lines: Line[] } }
	| { type: 'log'; data: { server: string; line: Line } }
	| { type: 'chat'; data: { server: string; message: ChatMessage } }
	| { type: 'cores'; data: CoreSample };

let socket: WebSocket | null = null;
let wanted = false;
let wait = 1000;
let timer: ReturnType<typeof setTimeout> | undefined;
let pending: Line[] = [];

function put<T extends { id: string }>(list: T[], item: T) {
	const index = list.findIndex((other) => other.id === item.id);
	if (index < 0) {
		list.push(item);
		return;
	}
	// In place, field by field: whatever reads only what did not change is
	// left alone, such as a form that loaded the settings of this server.
	const old = list[index] as Record<string, unknown>;
	for (const key of Object.keys(old)) if (!(key in item)) delete old[key];
	Object.assign(old, item);
}

/** What went wrong in an operation, in the user's language. */
export function reason(operation: Operation): string {
	if (!operation.error) return '';
	const [code, message] = operation.error;
	return maybe(`error.${code}`) ?? message;
}

/** Show a command or its answer among the lines of the game. */
export function echo(text: string, kind: 'in' | 'out') {
	if (pending.length) flush();
	const last = consoleLines.lines.at(-1)?.seq ?? 0;
	// Between the last line and the next one, which will be a whole number.
	consoleLines.lines.push({ seq: last + 0.0001, text, kind });
}

function flush() {
	const last = Math.floor(consoleLines.lines.at(-1)?.seq ?? -1);
	consoleLines.lines = [...consoleLines.lines, ...pending.filter((line) => line.seq > last)].slice(
		-LINES
	);
	pending = [];
}

function receive(message: Message) {
	switch (message.type) {
		case 'snapshot': {
			// Permissions may have changed.
			const { user, ...data } = message.data;
			signedIn(user);
			Object.assign(live, data, { ready: true });
			break;
		}
		case 'server':
			put(live.servers, message.data);
			break;
		case 'removed':
			live.servers = live.servers.filter((server) => server.id !== message.data);
			break;
		case 'operation': {
			const operation = message.data;
			const before = live.operations.find((other) => other.id === operation.id);
			put(live.operations, operation);
			if (operation.status === 'failed' && before?.status !== 'failed') {
				const name = live.servers.find((server) => server.id === operation.server)?.name;
				const title = maybe(`operation.${operation.kind}`) ?? operation.kind;
				toast.error(name ? `${name}: ${title}` : title, {
					description: reason(operation),
					duration: 12000
				});
			}
			break;
		}
		case 'game':
			live.game = message.data;
			break;
		case 'clusters':
			live.clusters = message.data;
			break;
		case 'cores':
			live.cores = [...live.cores, message.data].slice(-KEEP);
			break;
		case 'console':
			pending = [];
			consoleLines.server = message.data.server;
			consoleLines.lines = message.data.lines;
			break;
		case 'log':
			if (message.data.server !== consoleLines.server) break;
			// A map that is loading prints hundreds of lines at once.
			if (pending.length === 0) setTimeout(flush, 100);
			pending.push(message.data.line);
			break;
		case 'chat': {
			const { server, message: said } = message.data;
			if (reading?.server === server) reading.tell(said);
			else if (said.player) unread[server] = (unread[server] ?? 0) + 1;
		}
	}
}

export function connect() {
	wanted = true;
	if (socket) return;
	clearTimeout(timer);
	const scheme = location.protocol === 'https:' ? 'wss' : 'ws';
	const current = new WebSocket(`${scheme}://${location.host}/api/v1/ws`);
	socket = current;
	current.onopen = () => {
		live.connected = true;
		wait = 1000;
		if (watched) current.send(JSON.stringify({ console: watched }));
	};
	current.onmessage = (event) => receive(JSON.parse(event.data));
	current.onclose = () => {
		if (socket !== current) return;
		socket = null;
		live.connected = false;
		if (!wanted) return;
		// Also notices when the session is over and sends to the login page.
		void api.get('/auth/me').catch(() => {});
		timer = setTimeout(connect, wait);
		wait = Math.min(wait * 2, 15000);
	};
}

export function disconnect() {
	wanted = false;
	clearTimeout(timer);
	socket?.close();
	socket = null;
	Object.assign(live, {
		ready: false,
		connected: false,
		servers: [],
		operations: [],
		game: null,
		clusters: []
	});
}

let watched: string | null = null;

/** Follow the console of one server, or of none. */
export function watchConsole(server: string | null) {
	watched = server;
	if (consoleLines.server !== server) {
		consoleLines.server = server;
		consoleLines.lines = [];
	}
	if (socket?.readyState === WebSocket.OPEN) socket.send(JSON.stringify({ console: server }));
}

/** The operation in course on a server, or on the shared game with `null`. */
export function running(server: string | null): Operation | undefined {
	return live.operations.find(
		(operation) => operation.server === server && operation.status === 'running'
	);
}

/** Changes each time an operation of a server ends, to read lists again. */
export function finished(server: string): string {
	return live.operations
		.filter((operation) => operation.server === server && operation.status !== 'running')
		.map((operation) => operation.id)
		.join();
}

let catalog: Promise<Catalog> | null = null;
export function loadCatalog(): Promise<Catalog> {
	catalog ??= api.get<Catalog>('/catalog').catch((error) => {
		catalog = null;
		throw error;
	});
	return catalog;
}

export const MAP_NAMES: Record<string, string> = {
	TheIsland: 'The Island',
	ScorchedEarth: 'Scorched Earth',
	TheCenter: 'The Center',
	Aberration: 'Aberration',
	Extinction: 'Extinction',
	Ragnarok: 'Ragnarok',
	Valguero: 'Valguero',
	Astraeos: 'Astraeos',
	LostColony: 'Lost Colony',
	Genesis: 'Genesis',
	Dragontopia: 'Dragontopia'
};
export const mapName = (id: string) => MAP_NAMES[id] ?? id;

export const clusterName = (id: string | null) =>
	live.clusters.find((cluster) => cluster.id === id)?.name;

/** Run something against the API and show its error, if any. */
export async function attempt(work: () => Promise<unknown>, done?: string): Promise<boolean> {
	try {
		await work();
		if (done) toast.success(done);
		return true;
	} catch (error) {
		toast.error((error as Error).message || t('error.internal'));
		return false;
	}
}
