# 0001: One application, given its content by Cinema, Reader and Music

Status: accepted (2026-12-26). Follows Hearth's [0042](https://github.com/hearth-console/hearth/blob/main/docs/adr/0042-shared-interface-library.md), which gives the applications a base of their own.

## Context
Cinema, Reader and Music are used in the same way: a menu, a home with rows, grids, the page of a title, a search, settings, downloads, and then something that plays or is read. The base grew one component at a time, each once a second application needed it. What it holds today is the parts of pages, and each application still puts them together by itself:

- three states say where the focus is and what each button does: `src/browse.rs` with `src/title_page.rs`, `reader/core/src/state.rs`, `music/src/browsing.rs`;
- three homes, three grids, three searches, three pages of a title are drawn from them.

So a page is polished in one application and not in the others. The page of a film has a picture over the whole screen; that of a comic, a small cover on black.

## Decision
The base is a whole application that lacks its content. Each of the three is what it gives to the base, and what fills the screen once something is played or read.

| The base owns | An application brings |
|---|---|
| The menu, the stack of pages, the way back, the transitions | Which pages its menu has, and their icons |
| The home, its rows, and what it tells of the title that has the focus | What the rows hold, in order |
| The grid, and how the focus moves in it | The shape of a cover: upright, square or round |
| The page of a title: its picture, its words, its actions, what it holds, what is like it | The facts and the actions of a title; whether it holds covers, lines or seasons |
| A card, what a finger does on it, its marks: under way, finished, downloaded | What is under way, finished or downloaded |
| The search, the options, the dialogs, the settings, the servers, the downloads | Where to search, the entries that it alone has, how a server is talked to |
| The words that all of them say | The words of its content: Read, Episodes, Shuffle |

- **The state is in `hearth-kit`**, without Qt: which page is open, what has the focus, what a button or a finger does. It answers with what is asked for, such as an action on a title, and the application does it. The page of a title is one type for the three, and so is each other page.
- **The pages are in `hearth-kit-ui`.** An application describes its titles in the same terms, whatever they are, and a page never asks which application it is in. What differs is a value that it is given (a shape, a list of actions), never a test on a name.
- **The words of the content stay in the application**, with their translations. The base receives them ready to show.

What stays apart, because the player would give the reason too: the film player, the reader of comics and novels, the player of songs with its bar at the bottom of the pages, the guide of the television, and the sources of each.

The Kindle's application draws its own pages, for a screen that is slow and grey, from the same state.

## Order
Each step is one or more pull requests which give a page to the base and remove the three it replaces. All three applications work after each, by finger and with a controller, and `tests/controller/` walks them.

1. The page of a title, with the card that opens it.
2. The home and its rows.
3. The grids and the search.
4. The settings, the servers, the options and the dialogs.
5. The downloads, which only Cinema makes in the background today.
6. The menu and the stack of pages, once every page is in the base: the three states are then gone.

## Alternatives rejected
- **Bring each page of Reader and Music to the level of Cinema's.** They would drift apart again at the first change, as they did.
- **Rewrite the three at once on a new base.** Nothing could be released or compared until the end.
- **One application with three kinds of content.** They stay separate for the player, who may want only one, and each has a player of its own to carry.

## Consequences
- A page that enters the base takes the shape of the best of the three, and its look changes in the two others.
- `hearth-kit` depends on `hearth-controller`, for the buttons, without its reading of controllers.
- A change to a page is tried in the three applications.
- The rule of `AGENTS.md` that a part enters once a second application needs it holds for the rest: a page is needed by all three from the start.

## What would change it
An application whose pages have so little in common with the others that the base has to ask which one it is in.
