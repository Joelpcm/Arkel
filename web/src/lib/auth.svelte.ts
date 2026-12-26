import { goto } from '$app/navigation';
import { api, whenUnauthorized } from '$lib/api/client';
import { setLanguage, type Language } from '$lib/i18n';

export interface User {
	id: string;
	username: string;
	language: Language;
	global: string[];
	servers: Record<string, string[]>;
}

export const session = $state<{ user: User | null; version: string; setupNeeded: boolean }>({
	user: null,
	version: '',
	setupNeeded: false
});

export function signedIn(user: User) {
	session.user = user;
	session.setupNeeded = false;
	setLanguage(user.language);
}

/** Ask the panel who we are. Returns false when somebody has to sign in. */
export async function loadSession(): Promise<boolean> {
	const status = await api.get<{ version: string; setup_needed: boolean }>('/status');
	session.version = status.version;
	session.setupNeeded = status.setup_needed;
	if (status.setup_needed) return false;
	try {
		signedIn(await api.get<User>('/auth/me'));
		return true;
	} catch (error) {
		if ((error as { status?: number }).status === 401) return false;
		throw error;
	}
}

export async function logout() {
	await api.post('/auth/logout');
	session.user = null;
	await goto('/login');
}

/** Whether the user has a permission, everywhere or on one server. */
export function can(permission: string, server?: string): boolean {
	const user = session.user;
	if (!user) return false;
	if (user.global.includes(permission)) return true;
	return !!server && !!user.servers[server]?.includes(permission);
}

whenUnauthorized(() => {
	if (session.user) {
		session.user = null;
		void goto('/login');
	}
});
