/** The notice that an update is ready (UF-15). It stays until the player answers it, and takes nothing over. */

import { toast } from 'svelte-sonner';
import { APP_NAME } from '#lib/app-name.ts';
import { m } from '#lib/paraglide/messages.js';
import { updates } from './updates.svelte.ts';

const ID = 'update';

/** The version that the player knows of. */
let offered: string | null = null;

export function withdrawOffer(): void {
	if (offered === null) return;
	offered = null;
	toast.dismiss(ID);
}

/** Does nothing if this version was offered already, because the player may have chosen to do it later. */
export function offerRestart(version: string): void {
	if (version === offered) return;
	offered = version;
	const needsPassword = updates.state?.needsPermission;
	toast(needsPassword ? m.updates_notice_with_password() : m.updates_notice(), {
		id: ID,
		description: m.updates_notice_version({ app: APP_NAME, version }),
		duration: Infinity,
		action: { label: m.updates_restart(), onClick: () => void updates.restart() },
		cancel: { label: m.updates_later(), onClick: () => {} }
	});
}
