import type { AppError } from '#lib/bindings.ts';

/** The message of an error that a command threw. */
export function messageOf(e: unknown): string {
	const appError = e as Partial<AppError>;
	return typeof appError?.message === 'string' ? appError.message : String(e);
}
