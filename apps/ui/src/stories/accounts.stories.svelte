<!-- The player's accounts: their part of the profile on the Settings screen, and their windows (UF-02). -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import type { ComponentProps } from 'svelte';
	import { expect, fn, screen, userEvent, waitFor, within } from 'storybook/test';
	import AccountDialog from '#lib/accounts/AccountDialog.svelte';
	import AccountsSetting from '#lib/accounts/AccountsSetting.svelte';
	import SyncDialog from '#lib/accounts/SyncDialog.svelte';
	import TokenDialog from '#lib/accounts/TokenDialog.svelte';
	import { NO_FILTERS, type Account, type SyncReport } from '#lib/accounts/format.ts';
	import { animationsSettled } from './helpers.ts';

	const NOW = Date.UTC(2026, 11, 22, 12);

	const actions = {
		onadd: fn(),
		onedit: fn(),
		onremove: fn(),
		onsync: fn(),
		ondetails: fn(),
		oninterval: fn(),
		ontoken: fn(),
		ontokenretry: fn(),
		ontokenremove: fn()
	};
	const oncancel = fn();
	const onclose = fn();
	const onreviewall = fn();

	const report: SyncReport = {
		totals: { read: 1243, stored: 1240, continued: 0, alreadyPresent: 0, variants: 2, broken: 1 },
		filtered: 310,
		problems: [
			{
				what: 'https://www.chess.com/game/live/113250187',
				reason: 'Illegal move Rxe8 in position rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2'
			}
		],
		done: 14,
		of: 96,
		waitingUntil: null
	};
	const ann: Account = {
		id: 1,
		site: 'chesscom',
		name: 'Anna_L77',
		filters: { ...NO_FILTERS, speeds: ['blitz', 'rapid'], rated: true },
		syncedAt: NOW - 5 * 60_000,
		sync: { kind: 'done', report },
		ended: 1
	};
	const lichess: Account = { ...ann, id: 2, site: 'lichess', name: 'anna_l77', filters: NO_FILTERS };

	const { Story } = defineMeta({ title: 'Settings/Accounts' });

	type SettingArgs = Partial<ComponentProps<typeof AccountsSetting>>;
	type DialogArgs = ComponentProps<typeof AccountDialog>;
	type TokenArgs = ComponentProps<typeof TokenDialog>;

	async function choose(canvasElement: HTMLElement, button: RegExp, role: string, option: string) {
		await userEvent.click(within(canvasElement).getByRole('button', { name: button }));
		await userEvent.click(await screen.findByRole(role, { name: option }));
		await waitFor(() => expect(screen.queryByRole('menu')).toBeNull());
		await animationsSettled(document.body);
	}

	async function openDialog(name: string) {
		onclose.mockClear();
		onreviewall.mockClear();
		const dialog = await screen.findByRole('dialog', { name });
		await animationsSettled(document.body);
		return within(dialog);
	}
</script>

{#snippet setting(args: SettingArgs)}
	<AccountsSetting
		accounts={[ann, lichess]}
		syncEveryHours={6}
		token={{ kind: 'none' }}
		now={NOW}
		{...actions}
		{...args}
	/>
{/snippet}

{#snippet tokenDialog(args: TokenArgs)}
	<TokenDialog {...args} />
{/snippet}

{#snippet dialog(args: DialogArgs)}
	<AccountDialog {...args} />
{/snippet}

<!-- Verifies: FR-IMP-04 -->
<Story
	name="Up to date"
	template={setting}
	play={async ({ canvasElement }) => {
		const view = within(canvasElement);
		await expect(view.getAllByText('Checked 5 minutes ago')).toHaveLength(2);
		await expect(view.getByText('Only Blitz and Rapid, rated')).toBeVisible();
		await choose(canvasElement, /^Fetch new games:/, 'menuitemradio', 'Only when I ask');
		await expect(actions.oninterval).toHaveBeenLastCalledWith(null);
		await choose(canvasElement, /Anna_L77 at Chess.com/, 'menuitem', 'Fetch new games now');
		await expect(actions.onsync).toHaveBeenLastCalledWith(ann);
		await choose(canvasElement, /anna_l77 at Lichess/, 'menuitem', 'Remove');
		await expect(actions.onremove).toHaveBeenLastCalledWith(lichess);
	}}
/>

<Story name="None yet" args={{ accounts: [] }} template={setting} />

<Story
	name="Syncing"
	args={{
		accounts: [
			{ ...ann, sync: { kind: 'running', report } },
			{ ...lichess, sync: { kind: 'queued' } }
		]
	}}
	template={setting}
	play={async ({ canvasElement }) => {
		const view = within(canvasElement);
		await expect(view.getByRole('progressbar', { name: 'Progress of Anna_L77 at Chess.com' })).toBeVisible();
		await expect(view.getByText('1,240 games so far, month 15 of 96')).toBeVisible();
	}}
/>

<!-- Verifies: FR-IMP-11 -->
<Story
	name="Waiting for a busy site"
	args={{
		accounts: [{ ...ann, sync: { kind: 'running', report: { ...report, waitingUntil: NOW + 60_000 } } }]
	}}
	template={setting}
	play={async ({ canvasElement }) => {
		await expect(within(canvasElement).getByText('Waiting 60 s for Chess.com')).toBeVisible();
	}}
/>

<Story
	name="Failed"
	args={{
		accounts: [
			{
				...ann,
				sync: { kind: 'failed', reason: 'Chess.com has no player named “Anna_L77”.', report }
			}
		]
	}}
	template={setting}
	play={async ({ canvasElement }) => {
		await userEvent.click(within(canvasElement).getByRole('button', { name: /^Retry/ }));
		await expect(actions.onsync).toHaveBeenLastCalledWith(expect.objectContaining({ id: 1 }));
	}}
/>

<Story name="Error" args={{ accounts: null, error: 'The library file is damaged.' }} template={setting} />

<!-- Verifies: FR-IMP-05, UF-02 -->
<Story
	name="Add"
	args={{ open: true, onsave: fn(async () => null), oncancel, onclose }}
	template={dialog}
	play={async ({ args }) => {
		const view = await openDialog('Add an account');
		const add = view.getByRole('button', { name: 'Fetch my games' });
		await expect(add).toBeDisabled();
		await userEvent.click(view.getByRole('radio', { name: 'Lichess' }));
		await userEvent.type(view.getByRole('textbox', { name: 'Your name at Lichess' }), 'anna_l77');
		await userEvent.click(view.getByText('Which games'));
		for (const speed of ['Bullet', 'Blitz', 'Classical', 'Daily']) {
			await userEvent.click(view.getByRole('checkbox', { name: speed }));
		}
		await userEvent.click(view.getByRole('radio', { name: 'Rated' }));
		await userEvent.click(add);
		await expect(args.onsave).toHaveBeenCalledWith('lichess', 'anna_l77', {
			speeds: ['rapid'],
			rated: true,
			from: null,
			to: null
		});
		await waitFor(() => expect(onclose).toHaveBeenCalledOnce());
	}}
/>

<Story
	name="No such player"
	args={{ open: true, onsave: async () => 'Chess.com has no player named “anna”.', oncancel, onclose }}
	template={dialog}
	play={async () => {
		const view = await openDialog('Add an account');
		await userEvent.type(view.getByRole('textbox', { name: 'Your name at Chess.com' }), 'anna{Enter}');
		await expect(await view.findByRole('alert')).toHaveTextContent('Chess.com has no player named “anna”.');
		await expect(onclose).not.toHaveBeenCalled();
	}}
/>

<Story
	name="Closed while the name is looked up"
	args={{
		open: true,
		onsave: () => new Promise((resolve) => setTimeout(() => resolve(null), 200)),
		oncancel,
		onclose
	}}
	template={dialog}
	play={async () => {
		oncancel.mockClear();
		const view = await openDialog('Add an account');
		// The field for the name has the focus from the start.
		await waitFor(() => expect(view.getByRole('textbox', { name: 'Your name at Chess.com' })).toHaveFocus());
		await userEvent.keyboard('anna{Enter}');
		await expect(view.getByRole('button', { name: 'Looking up your name…' })).toBeDisabled();
		await userEvent.click(view.getByRole('button', { name: 'Cancel' }));
		await expect(oncancel).toHaveBeenCalledOnce();
		await expect(onclose).toHaveBeenCalledOnce();
		// The answer comes too late to close whatever is open by then.
		await new Promise((resolve) => setTimeout(resolve, 300));
		await expect(onclose).toHaveBeenCalledOnce();
	}}
/>

<Story
	name="Edit"
	args={{ open: true, account: ann, onsave: fn(async () => null), oncancel, onclose }}
	template={dialog}
	play={async ({ args }) => {
		const view = await openDialog('Edit account');
		await expect(view.getByRole('checkbox', { name: 'Bullet' })).not.toBeChecked();
		await userEvent.click(view.getByRole('checkbox', { name: 'Blitz' }));
		await userEvent.click(view.getByRole('checkbox', { name: 'Rapid' }));
		await userEvent.click(view.getByText('Which games'));
		await userEvent.click(view.getByRole('button', { name: 'Save' }));
		await expect(view.getByRole('alert')).toHaveTextContent('Choose at least one time control.');
		await userEvent.click(view.getByRole('checkbox', { name: 'Daily' }));
		// A date that isn't chosen says so.
		await expect(view.getAllByText('Any date')).toHaveLength(2);
		await userEvent.type(view.getByLabelText('From'), '2026-02-01');
		await expect(view.getAllByText('Any date')).toHaveLength(1);
		await userEvent.type(view.getByLabelText('Until'), '2026-01-01');
		await userEvent.click(view.getByRole('button', { name: 'Save' }));
		await expect(view.getByRole('alert')).toHaveTextContent('The first day is after the last one.');
		await expect(args.onsave).not.toHaveBeenCalled();
		await userEvent.clear(view.getByLabelText('From'));
		await userEvent.clear(view.getByLabelText('Until'));
		await userEvent.tab();
		await expect(view.getAllByText('Any date')).toHaveLength(2);
		await userEvent.click(view.getByRole('button', { name: 'Save' }));
		await expect(args.onsave).toHaveBeenCalledWith('chesscom', 'Anna_L77', {
			...ann.filters,
			speeds: ['daily']
		});
	}}
/>

<!-- Verifies: FR-IMP-05, UF-02, UF-11 -->
<Story
	name="Details of a sync"
	play={async () => {
		const view = await openDialog('Anna_L77 at Chess.com');
		await expect(view.getByText('1,240 games imported, 313 skipped.')).toBeVisible();
		await expect(view.getByText('310 games left out by your filters')).toBeVisible();
		await expect(view.getByRole('button', { name: 'Copy report' })).toBeVisible();
		await expect(view.getByRole('button', { name: 'Done' })).toHaveFocus();
		await userEvent.click(view.getByRole('button', { name: 'Analyze all games…' }));
		await expect(onreviewall).toHaveBeenCalledOnce();
	}}
>
	<SyncDialog open account={ann} {report} {onreviewall} {onclose} />
</Story>

<!-- Verifies: FR-IMP-03 -->
<Story
	name="Without a Lichess account"
	args={{ accounts: [ann] }}
	template={setting}
	play={async ({ canvasElement }) => {
		await expect(within(canvasElement).queryByText('Lichess token')).toBeNull();
	}}
/>

<Story
	name="With a token"
	args={{ token: { kind: 'sent' } }}
	template={setting}
	play={async ({ canvasElement }) => {
		const view = within(canvasElement);
		await expect(view.getByText('Lichess sends your own games faster with it.')).toBeVisible();
		await userEvent.click(view.getByRole('button', { name: 'Remove the token' }));
		await expect(actions.ontokenremove).toHaveBeenCalled();
	}}
/>

<Story
	name="Token refused"
	args={{ token: { kind: 'refused' } }}
	template={setting}
	play={async ({ canvasElement }) => {
		const view = within(canvasElement);
		await expect(view.getByText(/^Lichess no longer takes your token/)).toBeVisible();
		await userEvent.click(view.getByRole('button', { name: 'Replace the token' }));
		await expect(actions.ontoken).toHaveBeenCalled();
	}}
/>

<Story
	name="Keychain locked"
	args={{
		token: { kind: 'unreadable', reason: 'The system’s keychain can’t be used: the collection is locked' }
	}}
	template={setting}
	play={async ({ canvasElement }) => {
		await userEvent.click(within(canvasElement).getByRole('button', { name: 'Try again' }));
		await expect(actions.ontokenretry).toHaveBeenCalled();
	}}
/>

<!-- Verifies: FR-IMP-03 -->
<Story
	name="Add a token"
	args={{ open: true, onsave: fn(async () => null), oncancel, onclose }}
	template={tokenDialog}
	play={async ({ args }) => {
		const view = await openDialog('Lichess token');
		const save = view.getByRole('button', { name: 'Save' });
		await expect(save).toBeDisabled();
		const field = view.getByLabelText('Personal token');
		await expect(field).toHaveAttribute('type', 'password');
		await userEvent.type(field, 'lip_example');
		await userEvent.click(save);
		await expect(args.onsave).toHaveBeenCalledWith('lip_example');
		await waitFor(() => expect(onclose).toHaveBeenCalledOnce());
	}}
/>

<Story
	name="Unknown token"
	args={{
		open: true,
		onsave: async () => 'Lichess doesn’t know this token. Copy the whole token, or make a new one.',
		oncancel,
		onclose
	}}
	template={tokenDialog}
	play={async () => {
		const view = await openDialog('Lichess token');
		await userEvent.type(view.getByLabelText('Personal token'), 'lip_exam{Enter}');
		await expect(await view.findByRole('alert')).toHaveTextContent('Lichess doesn’t know this token.');
		await expect(onclose).not.toHaveBeenCalled();
	}}
/>
