# Beta test list

What the automated tests can't try: real computers, real sites and real drives. Each part names the systems it is for.
Install the app as [install.md](install.md) says.

**Use a test library.** Some of these tests delete everything, or pull out the drive that the library is on. If your own
games are already in Chesson on this computer, make a new user account in your system and test there.

For anything that isn't as described, open Help, choose **Report a problem**, and attach the report to
[a new issue](https://github.com/Shumini/Chesson/issues/new) with the number of the test, such as "B3". Read the report
before: it names your system and the last things that Chesson did.

## A. The first start

| | Do this | Right when | Systems |
| --- | --- | --- | --- |
| A1 | Install the app and open it for the first time | It opens. The only warnings are the ones that install.md describes | All |
| A2 | Enter your real name at Chess.com, and at Lichess | Each one is found within seconds, and Today fills with your games in the background | One is enough |
| A3 | Enter a name that nobody has | The app says that there is no such player, and you can go on | One is enough |
| A4 | Let the app download its puzzles. While that runs, turn the internet off for a minute and on again | The download goes on where it was. Train then shows a puzzle near the strength you chose | All |
| A5 | Sync an account with several thousand games, and use the app meanwhile | Nothing stutters. The jobs show how far it is, and Pause and Cancel work | One is enough |

## B. The library

Import some games first. Do B1 to B3 on Windows and on a Mac. B4 to B6 are for any system.

| | Do this | Right when |
| --- | --- | --- |
| B1 | In Settings, Your data, make a backup. Delete a game, then restore the backup | The app starts again, and the game is back |
| B2 | Move the library to another folder, and back | The app starts again each time with all games. The old folder no longer has the library |
| B3 | Delete everything | The app starts as on the first day. The backups are gone too, if you chose that |
| B4 | Move the library to a USB drive. Close the app, pull out the drive, and open the app | The app says that the library isn't there, and doesn't start an empty one. With the drive back, all games are there |
| B5 | Start moving the library to a USB drive, and pull the drive out halfway | The library is still in the old folder, complete |
| B6 | Move the library to a network drive | The app refuses it and says why. Your library stays where it was |

## C. Installing and updating

| | Do this | Right when | Systems |
| --- | --- | --- | --- |
| C1 | Install the beta, and wait for the next one | The app offers it within a day. After a restart it is there, with what is new, and your settings are as before | All |
| C2 | The same with the deb or rpm package, and on Windows with the msi | The system asks for your password, or on Windows for permission. If you refuse, the app says so and goes on working | Linux, Windows |
| C3 | Remove the app | It is gone from the list of apps. On Windows your games stay, unless you say that they shall go | All |
| C4 | Open the app on a Mac with an Intel processor | It opens and analyses a position | Mac |
| C5 | Open the AppImage and play some moves | Each move has its sound | Linux |

## D. The app in your system

| | Do this | Right when | Systems |
| --- | --- | --- | --- |
| D1 | Start an import of more than 30 seconds, and put another window in front | One notification, with the app's name and icon ([#87](https://github.com/Shumini/Chesson/issues/87)) | All |
| D2 | Set the system's text size to 150% | The text of the app is one and a half times as big, not more ([#79](https://github.com/Shumini/Chesson/issues/79)) | Windows |
| D3 | On the board press F, and Cmd+O. In a text field type an f | Each shortcut works once, and the text field gets its letter. View, Moves and Help in the menu bar do what they say | Mac |
| D4 | On the board, open the menu and choose Copy FEN ten times | It is copied each time ([#125](https://github.com/Shumini/Chesson/issues/125)) | Linux |
| D5 | Look at the app on your second screen, and move it from one to the other | Text and pieces are sharp on both | All |
| D6 | Close the lid during a review, and open it after a few minutes | The review goes on | All |
| D7 | After an evening with the app, look at what it uses while you do nothing in it | Hardly any processor time. Write down the memory ([#142](https://github.com/Shumini/Chesson/issues/142)) | All |
| D8 | Right-click beside the board, on a button, in a text field, and on selected text | Only the text field and the selected text show a menu, and it has no Reload ([#83](https://github.com/Shumini/Chesson/issues/83)) | Mac |

## E. Playing without a mouse or a screen

By people who use these every day, if we can find them ([#15](https://github.com/Shumini/Chesson/issues/15)).

| | Do this | Right when | Systems |
| --- | --- | --- | --- |
| E1 | With a screen reader, play ten moves on the board, with a capture, a promotion and Undo | You always know which piece is where, and what was played | NVDA, VoiceOver, Orca |
| E2 | Solve three puzzles that way | You know whose move it is, and whether your move was right | The same |
| E3 | Go through a whole review with the keyboard alone | You reach everything, and always see where you are | All |

## F. Chess

| | Do this | Right when |
| --- | --- | --- |
| F1 | Read the reviews of three of your own games | The explanations of your mistakes are right and clear. Write down each one that isn't, with its game and move ([#118](https://github.com/Shumini/Chesson/issues/118)) |
| F2 | Import a game that you exported from Chess.com, and one with notes from ChessBase | Moves, names, dates and notes are all there ([#70](https://github.com/Shumini/Chesson/issues/70)) |
| F3 | Use Today for a week | The plan fits the time you set, and the tasks fit your games |

## G. Speed, by the maintainer

Before each release, on the reference machine: `pnpm measure`, as [speed.md](specs/speed.md) says. On Windows and a Mac,
the first two times in the log show how long a start takes, and the games list and the board are judged by eye.
