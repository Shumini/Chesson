/** Copying, with a message about what became of it. */

import { toast } from 'svelte-sonner';
import { commands } from '#lib/bindings.ts';

export async function copyText(text: () => Promise<string>, done: string, failed: string): Promise<void> {
	try {
		await commands.copyText(await text());
		toast.success(done);
	} catch {
		toast.error(failed);
	}
}
