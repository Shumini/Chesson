/** The sections of Settings (FR-APP-09). Each has an address of its own, so that other screens can link to it. */

import { APP_NAME } from '#lib/app-name.ts';
import { m } from '#lib/paraglide/messages.js';

export type SectionId =
	'profile' | 'display' | 'board' | 'sounds' | 'shortcuts' | 'engine' | 'network' | 'data' | 'about';

export interface Section {
	id: SectionId;
	label: string;
	href: `/settings/${SectionId}`;
	/** Words for what is in it, to find it by. */
	keywords: string;
}

const section = (id: SectionId, label: string, keywords: string): Section => ({
	id,
	label,
	href: `/settings/${id}`,
	keywords
});

/** In the order in which they are shown. */
export const sections: readonly Section[] = [
	section('profile', m.settings_profile(), m.settings_profile_keywords()),
	section('display', m.display_title(), m.settings_display_keywords()),
	section('board', m.board_settings_title(), m.settings_board_keywords()),
	section('sounds', m.sounds_title(), m.settings_sounds_keywords()),
	section('shortcuts', m.action_show_shortcuts(), m.settings_shortcuts_keywords()),
	section('engine', m.engine_title(), m.settings_engine_keywords()),
	section('network', m.settings_network(), m.settings_network_keywords()),
	section('data', m.data_title(), m.settings_data_keywords()),
	section('about', m.about_title({ app: APP_NAME }), m.settings_about_keywords())
];

/** The section with this id, if there is one. */
export const sectionOf = (id: string | null | undefined): Section | undefined =>
	sections.find((section) => section.id === id);
