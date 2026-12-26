/** For the stories of the help and of the report of a problem. */

import { fn } from 'storybook/test';
import type { ReportPart } from '#lib/help/help.svelte.ts';
import { HOSTS } from './mock-settings.ts';

export const HELP = { hosts: HOSTS, ontopic: fn(), onreport: fn(), onclose: fn() };

export const REPORT: readonly ReportPart[] = [
	{
		name: 'versions.txt',
		text: 'Chesson: 0.1.0\nSystem: Linux (Ubuntu 24.04)\nKernel: 6.8.0\nProcessor: x86_64\nWeb view: 2.48.1\nEngine: Stockfish 19\nScoring: 6\nTime: 2026-12-26T10:15:00Z\n'
	},
	{
		name: 'chesson.log',
		text: '2026-12-26T10:14:31Z INFO the app starts version="0.1.0"\n2026-12-26T10:14:32Z INFO the library is open games=1156\n2026-12-26T10:14:58Z WARN the engine could not be started reason="No such file or directory (os error 2)"\n'
	}
];
