/** The notice that an update is ready (UF-15). It stays until the player answers it, and takes nothing over. */

import { toast } from 'svelte-sonner';
import { APP_NAME } from '#lib/app-name.ts';
import { m } from '#lib/paraglide/messages.js';
import { updates } from './updates.svelte.ts';

const ID = 'update';

export const withdrawOffer = () => void toast.dismiss(ID);

export function offerRestart(version: string): void {
	const needsPassword = updates.state?.needsPermission;
	toast(needsPassword ? m.updates_notice_with_password() : m.updates_notice(), {
		id: ID,
		description: m.updates_notice_version({ app: APP_NAME, version }),
		duration: Infinity,
		action: { label: m.updates_restart(), onClick: () => void updates.restart() },
		cancel: { label: m.updates_later(), onClick: () => {} }
	});
}
