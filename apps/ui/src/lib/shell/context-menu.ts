/** The browser's own menu on a right click. Outside of text it has commands such as Reload, which no app should show. */

/** What takes text. */
const FIELDS =
	'textarea, [contenteditable], input:not([type=checkbox], [type=radio], [type=button], [type=range])';

/** Whether the click is on something that can be cut, copied or pasted. */
function isOnText({ target, clientX: x, clientY: y }: MouseEvent): boolean {
	if (target instanceof Element && target.closest(FIELDS)) return true;
	const selection = getSelection();
	if (!selection || selection.isCollapsed) return false;
	const boxes = [...selection.getRangeAt(0).getClientRects()];
	return boxes.some((box) => x >= box.left && x <= box.right && y >= box.top && y <= box.bottom);
}

/** Keeps the browser's menu to texts from now on. Returns what undoes it. */
export function limitContextMenu(): () => void {
	const onContextMenu = (event: MouseEvent) => {
		if (!isOnText(event)) event.preventDefault();
	};
	addEventListener('contextmenu', onContextMenu);
	return () => removeEventListener('contextmenu', onContextMenu);
}
