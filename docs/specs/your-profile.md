---
requirements:
  - FR-APP-18
  - FR-IMP-10
  - UF-02
---

# Your profile

Settings has one section for who the player is: their name, their accounts at Chess.com and Lichess, and the names they
play under at clubs and tournaments. It replaces the separate Accounts and "Your names" cards, after a tester took the
"Your names" box for a Chess.com or Lichess name ([#96](https://github.com/Shumini/Chesson/issues/96)).

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-APP-18 | Each account shows its site beside its name; club names say what they are for and need no site | Story "Filled in" of the card |
| FR-APP-18, FR-IMP-10 | The player's name, an account's name and a club name each show the player's side | Store test with a game under each of them |
| FR-APP-18 | All of it survives a restart | Test of the commands with the same folder; accounts have theirs in `online-import.md` |

## Flow, screens and states

1. **Settings > Profile** starts with the player's name. Save or Enter keeps it, and an empty one removes it.
2. **Chess.com and Lichess accounts** is the list of accounts as it was, with the site beside each name. An account is
   linked by its name, without a login, and there can be several.
3. **Names at clubs and tournaments** are for games from files. The text says so, and points to the accounts for a name
   at Chess.com or Lichess.

The states are: filled in, nothing yet, being read (the name can't be typed yet), and an error above the fields.

![Your profile in Settings](../screenshots/settings-light.png)

## Which names are the player's

The player's own name, the names of their accounts and the club names all count, compared as in `game-library.md`. Only
the club names are stored as a list of their own (`my_names`). The others come from where they are kept, so each part of
the section shows exactly what the player put there.

## Edge cases

- The games of a removed or renamed account stay, so its old name moves to the club names, where it can be removed.
- A new name in the "Your name" field replaces the old one, which is usually a slip of the pen. A former name, such as
  the one before a wedding, can be added to the club names. An empty field removes the name.
- A club name can be the same as the player's own name or an account's. It stays when the other one changes.
- The import window asks "Which of these is you?". A name from the profile or an account can't be unticked there. The
  window then says that it is in the profile, and where to change it.
- An empty name and `?`, which files use for an unknown player, are nobody's.
- A name that is typed but not saved stays while accounts and club names change.

## Out of scope

- Several profiles in one installation: FR-APP-19, the first work of phase 3.
- An online Chesson account: there is none.
- The first run (UF-01), which asks for the same accounts: its own slice.

## Plan

- `store`: the player's name among the small settings, and one set of all names that are the player's.
- `apps/desktop`: `profile` and `set_profile_name` replace `my_names`.
- `apps/ui`: `ProfileCard` holds the name and the club names, and shows `AccountsSetting`, the former card, inside.
