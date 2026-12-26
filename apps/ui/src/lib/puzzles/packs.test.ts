import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, expect, it, vi } from 'vitest';
import { Packs } from './packs.svelte.ts';

vi.hoisted(() => vi.stubGlobal('window', globalThis));

afterEach(clearMocks);

it('keeps the old error until the next answer, except when the player tries again', async () => {
	let isUp = false;
	mockIPC((command) => {
		if (command === 'installed_packs') return [];
		if (command === 'network_hosts') return [];
		if (command === 'background_settings') return { offline: false };
		if (command !== 'offered_packs') throw new Error(`unexpected ${command}`);
		if (!isUp) throw new Error('GitHub answered with error 404');
		return [];
	});
	const packs = new Packs();
	await packs.load();
	expect(packs.lookError).toContain('404');

	const again = packs.load();
	expect(packs.lookError).toContain('404');
	await again;

	isUp = true;
	const retry = packs.retry();
	expect(packs.lookError).toBeNull();
	await retry;
	expect(packs.offers).toEqual([]);
	expect(packs.lookError).toBeNull();
});
