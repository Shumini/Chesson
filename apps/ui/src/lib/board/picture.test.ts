import { expect, it } from 'vitest';
import { drawBoard, type Look } from './picture.ts';

const look: Look = {
	light: '#eee',
	dark: '#777',
	coordOnLight: '#111',
	coordOnDark: '#fff',
	highlight: '#ff0',
	coordinates: true,
	font: '"Google Sans Flex Variable", sans-serif',
	color: (css) => (css.includes('edge') ? '#009' : css.startsWith('var(') ? '#00f' : css),
	opacity: () => '0.7',
	piece: (color, role) =>
		`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 45 45" width="45" height="45"><title>${color}${role}</title></svg>`
};
const scene = {
	fen: '4k3/8/8/8/4P3/8/8/4K3 b - - 0 1',
	orientation: 'w' as const,
	lastMove: { from: 'e2', to: 'e4' },
	shapes: [{ orig: 'e8', dest: 'e7', brush: 'best' } as const]
};

// Verifies: FR-REV-20
it('draws the board as the player sees it', () => {
	const svg = drawBoard(scene, look);
	expect(svg.match(/fill="#(?:eee|777)"/g)).toHaveLength(64);
	expect(svg.match(/fill="#ff0"/g)).toHaveLength(2);
	expect(svg).toContain('<rect x="4" y="4" width="1" height="1" fill="#ff0"></rect>');
	expect(svg).toContain('<svg x="4" y="0" width="1" height="1" viewBox="0 0 45 45"><title>bk</title>');
	// The edge of an arrow is under it.
	expect(svg).toMatch(
		/opacity="0.7">(<path[^>]*stroke="#009"[^>]*><\/path>){2}(<path[^>]*stroke="#00f"[^>]*><\/path>){2}/
	);
	expect(svg).toContain('font-family="&quot;Google Sans Flex Variable&quot;, sans-serif"');
	expect(svg.match(/<text/g)).toHaveLength(16);
	expect(svg.match(/xmlns=/g)).toHaveLength(1);
});

// Verifies: FR-REV-20, FR-REV-24
it('draws a circle around a square that is marked', () => {
	const shapes = [{ orig: 'c4', brush: 'threat' } as const, ...scene.shapes];
	const svg = drawBoard({ ...scene, shapes }, look);
	expect(svg).toMatch(
		/opacity="0.7"><circle cx="2.5" cy="4.5" [^>]*stroke="#009"[^>]*><\/circle><circle cx="2.5" cy="4.5" [^>]*stroke="#00f"/
	);
	expect(svg.match(/<circle/g)).toHaveLength(2);
	expect(svg.match(/<path/g)).toHaveLength(4);
	expect(drawBoard({ ...scene, orientation: 'b', shapes }, look)).toContain('<circle cx="5.5" cy="3.5"');
});

// Verifies: FR-REV-20
it('turns with the board', () => {
	const svg = drawBoard({ ...scene, orientation: 'b' }, look);
	expect(svg).toContain('<svg x="3" y="7" width="1" height="1" viewBox="0 0 45 45"><title>bk</title>');
	expect(svg).toContain('fill="#fff">h</text>');
});

// Verifies: FR-REV-20
it('has no letters and numbers where the board has none', () => {
	expect(drawBoard(scene, { ...look, coordinates: false })).not.toContain('<text');
});
