import { t, type Key } from '$lib/i18n';

/** An answer the panel refused. `code` is stable; the message is translated. */
export class ApiError extends Error {
	constructor(
		public status: number,
		public code: string,
		message: string
	) {
		const key = `error.${code}` as Key;
		const translated = t(key);
		super(translated === key ? message : translated);
	}
}

let onUnauthorized = () => {};
export function whenUnauthorized(run: () => void) {
	onUnauthorized = run;
}

export async function request<T>(method: string, path: string, body?: unknown): Promise<T> {
	let response: Response;
	const raw = body instanceof Blob;
	try {
		response = await fetch(`/api/v1${path}`, {
			method,
			headers: body === undefined || raw ? {} : { 'Content-Type': 'application/json' },
			body: body === undefined ? undefined : raw ? body : JSON.stringify(body)
		});
	} catch {
		throw new ApiError(0, 'offline', 'The panel does not answer');
	}
	if (response.status === 204) return undefined as T;
	const text = await response.text();
	let data: unknown = null;
	try {
		data = text ? JSON.parse(text) : null;
	} catch {
		// Not from the panel: a proxy error page, for example.
	}
	if (!response.ok) {
		const error = (data as { error?: { code: string; message: string } } | null)?.error;
		if (response.status === 401 && error?.code === 'unauthorized') onUnauthorized();
		throw new ApiError(
			response.status,
			error?.code ?? 'http',
			error?.message ?? response.statusText
		);
	}
	return data as T;
}

export const api = {
	get: <T>(path: string) => request<T>('GET', path),
	post: <T = void>(path: string, body?: unknown) => request<T>('POST', path, body ?? {}),
	put: <T = void>(path: string, body: unknown) => request<T>('PUT', path, body),
	patch: <T = void>(path: string, body: unknown) => request<T>('PATCH', path, body),
	delete: <T = void>(path: string) => request<T>('DELETE', path)
};
