export interface Question {
	title: string;
	text: string;
	action: string;
	danger?: boolean;
}

export const question = $state<{
	current: Question | null;
	answer: (yes: boolean) => void;
}>({ current: null, answer: () => {} });

/** Ask before doing something that is hard to undo. */
export function confirm(current: Question): Promise<boolean> {
	return new Promise((resolve) => {
		question.current = current;
		question.answer = (yes) => {
			question.current = null;
			resolve(yes);
		};
	});
}
