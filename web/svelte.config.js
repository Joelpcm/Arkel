import adapter from '@sveltejs/adapter-static';
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';

/** @type {import('@sveltejs/kit').Config} */
const config = {
	preprocess: [vitePreprocess()],
	kit: { adapter: adapter({ fallback: 'index.html' }) },
	compilerOptions: {
		// Raised by the shared ui/ components, which read props once on purpose.
		warningFilter: (warning) =>
			!['state_referenced_locally', 'const_tag_deprecated'].includes(warning.code)
	}
};

export default config;
