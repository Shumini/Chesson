<!-- The player's profile on the Settings screen: their name, their accounts and the names of clubs and tournaments. -->
<script module lang="ts">
	import { defineMeta } from '@storybook/sveltekit';
	import type { ComponentProps } from 'svelte';
	import { expect, fn, userEvent, waitFor, within } from 'storybook/test';
	import AccountsSetting from '#lib/accounts/AccountsSetting.svelte';
	import { NO_FILTERS, type Account } from '#lib/accounts/format.ts';
	import type { ProfileDto_Serialize as Profile } from '#lib/bindings.ts';
	import ProfileCard from '#lib/profile/ProfileCard.svelte';

	const NOW = Date.UTC(2026, 11, 23, 12);

	const onname = fn();
	const onmark = fn();

	const anna: Profile = { name: 'Anna Lindqvist', otherNames: ['A. Lindqvist', 'Lindqvist-Berg, Anna'] };
	const chesscom: Account = {
		id: 1,
		site: 'chesscom',
		name: 'Anna_L77',
		filters: NO_FILTERS,
		syncedAt: NOW - 5 * 60_000,
		sync: { kind: 'none' },
		ended: null
	};
	const lichess: Account = { ...chesscom, id: 2, site: 'lichess', name: 'anna_l77' };

	type Args = Partial<ComponentProps<typeof ProfileCard>> & { accounts?: Account[] };

	const { Story } = defineMeta({ title: 'Settings/Your profile' });

	/** The profile that the player changes in the story. */
	let changing = $state.raw<Profile>({ name: null, otherNames: [] });
</script>

{#snippet card({ accounts = [], profile = null, error }: Args)}
	<ProfileCard {profile} {error} {onname} {onmark}>
		<AccountsSetting
			{accounts}
			syncEveryHours={6}
			token={{ kind: 'none' }}
			now={NOW}
			onadd={fn()}
			onedit={fn()}
			onremove={fn()}
			onsync={fn()}
			ondetails={fn()}
			oninterval={fn()}
			ontoken={fn()}
			ontokenretry={fn()}
			ontokenremove={fn()}
		/>
	</ProfileCard>
{/snippet}

<!-- Verifies: FR-APP-18, FR-IMP-10 -->
<Story
	name="Filled in"
	args={{ profile: anna, accounts: [chesscom, lichess] }}
	template={card}
	play={async ({ canvasElement }) => {
		const view = within(canvasElement);
		await expect(view.getByRole('textbox', { name: 'Your name' })).toHaveValue('Anna Lindqvist');
		const accounts = within(view.getByRole('region', { name: 'Chess.com and Lichess accounts' }));
		const rows = accounts.getAllByRole('listitem').map((row) => row.querySelector('p')?.textContent.trim());
		await expect(rows).toEqual(['Anna_L77 Chess.com', 'anna_l77 Lichess']);

		const names = within(view.getByRole('region', { name: 'Names at clubs and tournaments' }));
		await expect(names.getByText(/^For games from files/)).toBeVisible();
		await userEvent.click(names.getByRole('button', { name: 'Remove A. Lindqvist' }));
		await expect(onmark).toHaveBeenLastCalledWith('A. Lindqvist', false);
		const field = names.getByRole('textbox', { name: 'Names at clubs and tournaments' });
		await userEvent.type(field, 'Lindqvist A{Enter}');
		await expect(onmark).toHaveBeenLastCalledWith('Lindqvist A', true);
		await expect(field).toHaveValue('');
	}}
/>

<Story name="Nothing yet" args={{ profile: { name: null, otherNames: [] } }} template={card} />

<Story name="Error" args={{ error: 'The library file is damaged.' }} template={card} />

<!-- Verifies: FR-APP-18 -->
<Story
	name="Changing the name"
	play={async ({ canvasElement }) => {
		onname.mockClear();
		changing = { name: 'Anna', otherNames: [] };
		const view = within(canvasElement);
		const field = view.getByRole('textbox', { name: 'Your name' });
		await waitFor(() => expect(field).toHaveValue('Anna'));
		await userEvent.type(field, ' {Enter}');
		await expect(onname).not.toHaveBeenCalled();
		await expect(view.getByRole('button', { name: 'Save' })).toBeDisabled();
		await userEvent.type(field, 'Lindqvist');
		// What is typed stays when something else in the profile changes.
		await userEvent.type(
			view.getByRole('textbox', { name: 'Names at clubs and tournaments' }),
			'A. L.{Enter}'
		);
		await expect(await view.findByText('A. L.')).toBeVisible();
		await expect(field).toHaveValue('Anna Lindqvist');
		await userEvent.click(view.getByRole('button', { name: 'Save' }));
		await expect(onname).toHaveBeenLastCalledWith('Anna Lindqvist');
		await expect(field).toHaveValue('Anna Lindqvist');
	}}
>
	<ProfileCard
		profile={changing}
		onname={(name) => {
			onname(name);
			changing = { ...changing, name };
		}}
		onmark={(name) => (changing = { ...changing, otherNames: [...changing.otherNames, name] })}
	>
		<p>…</p>
	</ProfileCard>
</Story>
