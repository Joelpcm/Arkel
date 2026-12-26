<script lang="ts">
	import { defaultKeymap, history, historyKeymap } from '@codemirror/commands';
	import { StreamLanguage, syntaxHighlighting, defaultHighlightStyle } from '@codemirror/language';
	import { properties } from '@codemirror/legacy-modes/mode/properties';
	import { highlightSelectionMatches, search, searchKeymap } from '@codemirror/search';
	import { Compartment, EditorState } from '@codemirror/state';
	import { oneDark } from '@codemirror/theme-one-dark';
	import {
		drawSelection,
		EditorView,
		highlightActiveLine,
		keymap,
		lineNumbers
	} from '@codemirror/view';
	import { mode } from 'mode-watcher';
	import { onMount } from 'svelte';

	let {
		value = $bindable(''),
		readonly = false,
		label
	}: { value?: string; readonly?: boolean; label: string } = $props();

	let host: HTMLElement;
	let view: EditorView | undefined;
	const theme = new Compartment();
	const themeFor = (name: string | undefined) =>
		name === 'light' ? syntaxHighlighting(defaultHighlightStyle) : oneDark;

	onMount(() => {
		view = new EditorView({
			parent: host,
			state: EditorState.create({
				doc: value,
				extensions: [
					lineNumbers(),
					history(),
					drawSelection(),
					highlightActiveLine(),
					highlightSelectionMatches(),
					search({ top: true }),
					keymap.of([...defaultKeymap, ...historyKeymap, ...searchKeymap]),
					StreamLanguage.define(properties),
					theme.of(themeFor(mode.current)),
					EditorState.readOnly.of(readonly),
					EditorView.lineWrapping,
					EditorView.contentAttributes.of({ 'aria-label': label }),
					EditorView.theme({
						'&': { height: '60vh', fontSize: '13px' },
						'.cm-scroller': { fontFamily: 'ui-monospace, monospace' }
					}),
					EditorView.updateListener.of((update) => {
						if (update.docChanged) value = update.state.doc.toString();
					})
				]
			})
		});
		return () => view?.destroy();
	});

	// Changes that come from outside: discarding, or loading another version.
	$effect(() => {
		const next = value;
		if (view && view.state.doc.toString() !== next) {
			view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: next } });
		}
	});
	$effect(() => {
		view?.dispatch({ effects: theme.reconfigure(themeFor(mode.current)) });
	});

	export function goTo(line: number) {
		if (!view) return;
		const place = view.state.doc.line(Math.min(line, view.state.doc.lines));
		view.dispatch({ selection: { anchor: place.from }, scrollIntoView: true });
		view.focus();
	}
</script>

<div bind:this={host} class="overflow-hidden rounded-lg border"></div>
