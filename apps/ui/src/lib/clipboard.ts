/** Copying, with a message about what became of it. */

import { toast } from 'svelte-sonner';

export async function copyText(text: () => Promise<string>, done: string, failed: string): Promise<void> {
	try {
		await navigator.clipboard.writeText(await text());
		toast.success(done);
	} catch {
		toast.error(failed);
	}
}
