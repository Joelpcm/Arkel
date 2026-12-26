import tailwindcss from '@tailwindcss/vite';
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vite';

const target = process.env.ARKEL_DEV_API ?? 'http://localhost:8080';

export default defineConfig({
	plugins: [tailwindcss(), sveltekit()],
	server: {
		// The panel only accepts changes whose Origin matches its Host.
		proxy: { '/api': { target, ws: true, changeOrigin: false } }
	}
});
