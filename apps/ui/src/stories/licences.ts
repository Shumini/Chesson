/** A short list of licences for the stories, with texts that are cut short. */

import type { Licences } from '#lib/about/about.svelte.ts';

const MIT = (holder: string) => `MIT License

Copyright (c) ${holder}

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the Software without restriction, including without limitation the
rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED.`;

export const LICENCES: Licences = {
	parts: [
		{
			name: 'Chesson',
			version: '0.1.0',
			licence: 'GPL-3.0-or-later',
			authors: 'The Chesson authors',
			source: 'https://github.com/Shumini/Chesson',
			texts: [0, 1]
		},
		{
			name: 'cburnett piece set',
			version: null,
			licence: 'GPL-2.0-or-later',
			authors: 'Colin M.L. Burnett, via the Lichess repository',
			source: null,
			texts: [0]
		},
		{
			name: 'Stockfish 19',
			version: null,
			licence: 'GPL-3.0-or-later',
			authors: 'The Stockfish developers',
			source: 'https://github.com/official-stockfish/Stockfish/tree/sf_19',
			texts: [0]
		}
	],
	packages: [
		{
			name: '@lichess-org/chessground',
			version: '10.1.1',
			licence: 'GPL-3.0-or-later',
			authors: 'Thibault Duplessis',
			source: 'https://github.com/lichess-org/chessground',
			texts: [0]
		},
		{
			name: 'svelte',
			version: '5.56.0',
			licence: 'MIT',
			authors: '',
			source: 'https://svelte.dev',
			texts: [2]
		},
		{
			name: 'unicode-ident',
			version: '1.0.24',
			licence: '(MIT OR Apache-2.0) AND Unicode-3.0',
			authors: 'David Tolnay',
			source: 'https://github.com/dtolnay/unicode-ident',
			texts: [3, 4]
		}
	],
	texts: [
		`GNU GENERAL PUBLIC LICENSE
                       Version 3, 29 June 2007

 Copyright (C) 2007 Free Software Foundation, Inc. <https://fsf.org/>
 Everyone is permitted to copy and distribute verbatim copies
 of this license document, but changing it is not allowed.`,
		'Additional permission under section 7 of the GNU General Public License for app stores.',
		MIT('2016-2026 Svelte Contributors'),
		MIT('the authors of unicode-ident: David Tolnay'),
		'UNICODE LICENSE V3\n\nCOPYRIGHT AND PERMISSION NOTICE'
	]
};
