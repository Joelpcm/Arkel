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
	if (!response.ok) throw failure(response.status, data, response.statusText);
	return data as T;
}

function failure(status: number, data: unknown, text: string): ApiError {
	const error = (data as { error?: { code: string; message: string } } | null)?.error;
	if (status === 401 && error?.code === 'unauthorized') onUnauthorized();
	return new ApiError(status, error?.code ?? 'http', error?.message ?? text);
}

/** Send a file. Only `XMLHttpRequest` says how much has been sent. */
export function upload<T>(
	path: string,
	file: File,
	progress: (percent: number) => void,
	signal: AbortSignal
): Promise<T> {
	return new Promise((resolve, reject) => {
		const xhr = new XMLHttpRequest();
		xhr.open('POST', `/api/v1${path}`);
		xhr.responseType = 'json';
		xhr.setRequestHeader('Content-Type', 'application/octet-stream');
		xhr.upload.onprogress = (event) =>
			event.lengthComputable && progress((100 * event.loaded) / event.total);
		xhr.onload = () =>
			xhr.status < 300
				? resolve(xhr.response as T)
				: reject(failure(xhr.status, xhr.response, xhr.statusText));
		xhr.onerror = () => reject(new ApiError(0, 'offline', 'The panel does not answer'));
		xhr.onabort = () => reject(new DOMException('Aborted', 'AbortError'));
		signal.addEventListener('abort', () => xhr.abort());
		xhr.send(file);
	});
}

export const api = {
	get: <T>(path: string) => request<T>('GET', path),
	post: <T = void>(path: string, body?: unknown) => request<T>('POST', path, body ?? {}),
	put: <T = void>(path: string, body: unknown) => request<T>('PUT', path, body),
	patch: <T = void>(path: string, body: unknown) => request<T>('PATCH', path, body),
	delete: <T = void>(path: string) => request<T>('DELETE', path)
};
