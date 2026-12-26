import adapter from '@sveltejs/adapter-static';
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';

/** @type {import('@sveltejs/kit').Config} */
const config = {
	preprocess: [vitePreprocess()],
	kit: {
		adapter: adapter({ fallback: 'index.html' }),
		csp: {
			mode: 'hash',
			directives: {
				'default-src': ['self'],
				'script-src': ['self'],
				// Components place menus and bars with style attributes.
				'style-src': ['self', 'unsafe-inline'],
				// Pictures of the mods.
				'img-src': ['self', 'data:', 'https://*.forgecdn.net'],
				'connect-src': ['self', 'ws:', 'wss:'],
				'object-src': ['none'],
				'base-uri': ['none'],
				'form-action': ['self']
			}
		}
	},
	compilerOptions: {
		// Raised by the shared ui/ components, which read props once on purpose.
		warningFilter: (warning) =>
			!['state_referenced_locally', 'const_tag_deprecated'].includes(warning.code)
	}
};

export default config;
