/** Stands in for the library where the choices of the player are kept. */

import type { ChoiceDto, ChoiceNameDto as ChoiceName } from '#lib/bindings.ts';

export const mockChoices = (stored: Map<string, string>) => ({
	choices: async (): Promise<ChoiceDto[]> =>
		[...stored].map(([name, value]) => ({ name: name as ChoiceName, value })),
	keepChoice: async (name: ChoiceName, value: string): Promise<null> => {
		stored.set(name, value);
		return null;
	}
});
