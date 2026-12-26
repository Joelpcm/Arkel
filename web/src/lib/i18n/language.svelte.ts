export type Language = 'es' | 'en';

const STORAGE = 'arkel-language';

function initial(): Language {
	if (typeof localStorage === 'undefined') return 'es';
	const saved = localStorage.getItem(STORAGE);
	if (saved === 'es' || saved === 'en') return saved;
	return navigator.language.startsWith('es') ? 'es' : 'en';
}

export const language = $state<{ current: Language }>({ current: initial() });

export function setLanguage(value: Language) {
	language.current = value;
	localStorage.setItem(STORAGE, value);
	document.documentElement.lang = value;
}
