/** What the help is about (NFR-USE-08): a page for each screen, how moves are judged, and privacy. */

import { APP_NAME } from '#lib/app-name.ts';
import { formatScore } from '#lib/analyze/score.ts';
import { m } from '#lib/paraglide/messages.js';
import { destinationOf, destinations, type Destination } from '#lib/shell/navigation.ts';

export type TopicId = Destination['id'] | 'moves' | 'privacy';

export interface Topic {
	id: TopicId;
	title: string;
	paragraphs: readonly string[];
}

const app = APP_NAME;

const screens: Record<Destination['id'], readonly string[]> = {
	today: [m.help_today_plan(), m.help_today_start({ app }), m.help_today_swap(), m.help_today_day()],
	history: [
		m.help_history_games(),
		m.help_history_colours(),
		m.help_history_name({ app }),
		m.help_history_reviews()
	],
	review: [
		m.help_review_seal(),
		m.help_review_arrows(),
		m.help_review_graph(),
		m.help_review_try(),
		m.help_review_deeper()
	],
	train: [
		m.help_train_rated(),
		m.help_train_rush(),
		m.help_train_mistakes(),
		m.help_train_menu(),
		m.help_train_solved(),
		m.help_train_offline()
	],
	analyze: [
		m.help_analyze_start(),
		m.help_analyze_numbers({
			white: formatScore({ kind: 'cp', value: 100 }),
			black: formatScore({ kind: 'cp', value: -100 }),
			mate: formatScore({ kind: 'mate', value: 3 })
		}),
		m.help_analyze_set_up(),
		m.help_analyze_save()
	],
	settings: [m.help_settings_find({ app }), m.help_settings_data()]
};

/** In the order in which they are shown. The window adds a list to the last two. */
export const topics: readonly Topic[] = [
	...destinations.map(({ id, label }) => ({ id, title: label, paragraphs: screens[id] })),
	{
		id: 'moves',
		title: m.help_moves(),
		paragraphs: [m.help_moves_rating(), m.help_moves_accuracy(), m.help_moves_estimate()]
	},
	{
		id: 'privacy',
		title: m.help_privacy(),
		paragraphs: [
			m.privacy_everyone({ app }),
			m.privacy_offline(),
			m.privacy_token(),
			m.privacy_reports(),
			m.privacy_delete()
		]
	}
];

/** The help for the screen with this path. */
export const topicOf = (path: string): TopicId => destinationOf(path)?.id ?? 'today';
