import { es } from './es';
import { en } from './en';
import { language, setLanguage, type Language } from './language.svelte';

export type Key = keyof typeof es;
export { language, setLanguage, type Language };

const tables: Record<Language, Record<Key, string>> = { es, en };

/** Translate a key, replacing `{name}` with the given values. */
export function t(key: Key, values: Record<string, string | number> = {}): string {
	const text = tables[language.current][key] ?? key;
	return text.replace(/\{(\w+)\}/g, (whole, name) => String(values[name] ?? whole));
}

/** `t` for keys built at run time: returns undefined when there is none. */
export function maybe(key: string): string | undefined {
	return tables[language.current][key as Key];
}
