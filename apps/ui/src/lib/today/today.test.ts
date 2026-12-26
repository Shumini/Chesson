import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, expect, it, vi } from 'vitest';
import { PLAN } from '../../stories/mock-today.ts';
import { Today } from './today.svelte.ts';

vi.hoisted(() => vi.stubGlobal('window', globalThis));

afterEach(clearMocks);

const review = PLAN.tasks[0]!;
const puzzles = PLAN.tasks[2]!;
const without = (id: number) => ({ ...PLAN, tasks: PLAN.tasks.filter((task) => task.id !== id) });
const finished = (id: number) => ({
	...PLAN,
	tasks: PLAN.tasks.map((task) => (task.id === id ? { ...task, isFinished: true } : task))
});

/** Answers with these, and says what was asked. */
function answering(answers: Record<string, () => unknown>): () => string[] {
	const asked: string[] = [];
	mockIPC((command) => {
		asked.push(command);
		return answers[command]?.() ?? null;
	});
	return () => asked;
}

// Verifies: FR-TOD-05
it('reads the plan once for changes that come together, and again for a later one', async () => {
	let onread = () => {};
	const asked = answering({
		open_today: () => {
			onread();
			return PLAN;
		}
	});
	const today = new Today();
	await Promise.all([today.read(), today.read(), today.read()]);
	expect(asked()).toEqual(['open_today', 'latest_game']);

	let later: Promise<void> | undefined;
	onread = () => (later ??= today.read());
	await today.read();
	await later;
	expect(asked()).toHaveLength(6);
	expect([today.plan, today.next]).toEqual([PLAN, review]);
});

// Verifies: UF-04
it('goes from a task to its result, and to the next one', async () => {
	let plan = PLAN;
	const asked = answering({
		start_task: () => PLAN,
		finish_review_task: () => (plan = finished(review.id)),
		open_today: () => (plan = finished(puzzles.id))
	});
	const today = new Today();
	await today.finish();
	expect(asked()).toEqual([]);

	expect(await today.start(review.id)).toBe(true);
	expect(today.task).toEqual(review);
	await today.finish();
	expect([today.task, today.result]).toEqual([null, plan.tasks[0]]);
	expect(today.next?.id).toBe(PLAN.tasks[1]!.id);
	today.closeResult();
	expect(today.result).toBeNull();

	await today.start(puzzles.id);
	await today.finish();
	expect(today.result?.id).toBe(puzzles.id);
	expect(asked()).toEqual(['start_task', 'finish_review_task', 'start_task', 'leave_task', 'open_today']);
});

it('leaves a task once', async () => {
	const asked = answering({ start_task: () => PLAN });
	const today = new Today();
	await today.start(puzzles.id);
	await Promise.all([today.leave(), today.leave()]);
	expect(today.task).toBeNull();
	expect(asked()).toEqual(['start_task', 'leave_task']);
});

// Verifies: FR-TOD-04
it('reads the plan again if a task is not in it any more, and says so', async () => {
	answering({
		open_today: () => without(puzzles.id),
		start_task: () => {
			throw { code: 'invalidInput', message: 'gone' };
		}
	});
	const today = new Today();
	expect(await today.start(puzzles.id)).toBe(false);
	expect([today.error, today.task, today.plan?.tasks]).toEqual(['gone', null, without(puzzles.id).tasks]);
	await today.read();
	expect(today.error).toBeNull();
});
