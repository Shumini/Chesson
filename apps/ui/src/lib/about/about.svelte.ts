/** What Settings says about the app itself (FR-APP-15): its versions, its source code and its licences. */

import {
	commands,
	type AppInfo,
	type LicencesDto_Serialize as Licences,
	type NoticeDto_Serialize as Notice
} from '#lib/bindings.ts';
import { messageOf } from '#lib/errors.ts';

export type { AppInfo, Licences, Notice };

class About {
	/** `null` until it is known. */
	info = $state.raw<AppInfo | null>(null);
	/** The name of the engine with its version. `null` until it has answered. */
	engine = $state<string | null>(null);
	/** `null` until they are read. */
	licences = $state.raw<Licences | null>(null);
	/** Why something could not be found out or opened. */
	error = $state<string | null>(null);
	/** Why the licences could not be read. */
	licencesError = $state<string | null>(null);

	async load(): Promise<void> {
		this.error = null;
		await Promise.all([
			this.#run(async () => void (this.info = await commands.appInfo())),
			this.#run(async () => void (this.engine = await commands.engineName()))
		]);
	}

	openSourceCode = () => {
		this.error = null;
		return this.#run(() => commands.openWebPage('sourceCode'));
	};

	/** They are half a megabyte or more, so they are read when the player asks for them. */
	loadLicences = async () => {
		this.licencesError = null;
		try {
			this.licences ??= await commands.licences();
		} catch (e) {
			this.licencesError = messageOf(e);
		}
	};

	async #run(work: () => Promise<unknown>): Promise<void> {
		try {
			await work();
		} catch (e) {
			this.error = messageOf(e);
		}
	}
}

export const about = new About();

/** The parts whose name, licence or authors have all of these words. */
export function matching(notices: readonly Notice[], text: string): Notice[] {
	const words = text.toLowerCase().split(/\s+/).filter(Boolean);
	return notices.filter(({ name, licence, authors }) => {
		const all = `${name} ${licence} ${authors}`.toLowerCase();
		return words.every((word) => all.includes(word));
	});
}
