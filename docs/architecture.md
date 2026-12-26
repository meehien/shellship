# How ShellShip is made

ShellShip has one application and three versions of its window: GTK, Qt (for Plasma), and Slint (for Windows and macOS). The application is written once in Rust, so that a version only has to draw what the application gives it and to say what the user has done.

| Crate | What it has |
|---|---|
| `shellship-core` | The engine: ssh, transfers, keys |
| `shellship-model` | Settings, connections, the queue, and in `src/ui/` the definitions of the interface |
| `shellship-ui` | The application: what each window shows and what happens when something is pressed |
| `shellship-app`, `shellship-qt`, `shellship-desktop` | The versions for GTK, Qt, and Windows with macOS |

All of this is compiled into one program. There is no language of our own and nothing is interpreted when the program runs, because a definition is only a Rust function that returns a value (e.g. the entries of a menu).

## Where to change something

| What | Where |
|---|---|
| The name, the keys or the menu of an action, or the order of a menu | `shellship-model/src/ui/actions.rs` |
| An option in the settings or of a connection | `shellship-model/src/ui/options.rs`, `shellship-model/src/sites.rs` |
| The items of the toolbar, where the parts of the window are, the size of a window | `toolbar.rs`, `arrange.rs` and `layout.rs` in the same folder |
| Colors and icons | `theme.rs`, `icons.rs` and `signs.rs` in the same folder |
| If something is a window or a sheet, where its buttons are and how it is drawn | `Stand` in `shellship-ui/src/design.rs`: a frame chooses what it is for, and everything else follows from it |
| What is different in one version | `shellship-ui/src/exceptions.rs` |
| What a window shows and does | `shellship-ui/src/frames/`, one file for each kind of window |
| What a click or a key does | `shellship-ui/src/act.rs` for actions, `user.rs` for everything else |
| A word that a version draws by itself, e.g. the hover text of the button for a new tab | `shellship-ui/src/words.rs` |

A change there is in all versions after the next build. The reference of all windows shows what has changed (see below), so it has to be accepted in the same commit.

A new kind of row or button is the only thing that needs code in each version. It is a new entry of an enum in `shellship-ui/src/draw.rs`, therefore no version compiles after this until it draws the new kind.

## How a version is connected

`Screen` (`shellship-ui/src/screen.rs`) is what a version has to be able to draw: the panes, the bars, the windows inside or beside the main one, and menus. Each function gets a value from `draw.rs`, and it is only called when its part has changed. Long lists are asked for one row at a time, so that only the rows which are seen have to be made.

`System` (`system.rs`) is what the desktop or the operating system does in its own way: the trash, the clipboard, passwords, file dialogs and dragging files to other programs. Slint also leaves the drawing of letters to the system.

`user.rs` has one function for each thing that the user can do, and a version calls these functions and nothing else.

The Qt version is written in C++, therefore `cbindgen` makes its header from the Rust code during the build. A change on one side is an error on the other because of this.

## Windows and sheets

Beside the main window there are only two elements, and the definition (`FrameKind` in `draw.rs`) is built on them. Both have the same content, i.e. a title, rows or a table, and buttons, and the code calls this a frame.

| | Window | Sheet |
|---|---|---|
| What it is for | Everything one looks at or works with, e.g. Settings, Connections, Quick Open, About | A question or a small form that has to be answered first |
| Where it is | Anywhere on the screen | In the middle of the window that asked |
| What it holds up | Nothing | The window that asked, which is dimmed. All others stay in use |
| Title bar | As all windows of the system | None, so it can't be moved |
| How it closes | Its close button | Its own buttons. One of them changes nothing, and Escape presses it |

The name is from macOS. Windows and GNOME call a sheet a dialog, and their guidelines ask for the same: it belongs to one window, holds up only that one, and always has a button that changes nothing. The order of the buttons is the one of each system (`ActionFirst` in `exceptions.rs`). Return never presses a button by which something is lost.

## Where the versions are different

Some things are different on purpose, because each desktop has its own conventions. All of them are in one list (`shellship-ui/src/exceptions.rs`), where each has a name, the versions it is for, and its reason. The code asks for an exception by its name, so nothing in it depends on a version directly. [exceptions.md](exceptions.md) shows this list and is made from it.

To add an exception one writes a line in this list and uses its name where the difference is. To make the versions alike again the line is deleted, and the compiler then names each place that used it.

## What makes sure that it stays like this

Nobody has to remember these rules, because each of them is checked by one of the following:

- **The compiler:** a version does not have the engine or the model among its dependencies, so it cannot use them. The values of `draw.rs` can only be made by `shellship-ui`, because they have no public constructor.
- **The kind of a window** is private to `shellship-ui`. A version only gets what follows from it (`Design` in `draw.rs`), therefore it cannot decide by the kind.
- **`shellship-ui/tests/architecture.rs`** refuses a version that depends on more than `shellship-ui`, has words of its own, or has one answer for several kinds that it does not know.
- **The reference** has every window of all versions with each text and control, its state, place and size. The tests open all windows again and compare them with it. `tests/reference.rs` does this for Windows and macOS, and `scripts/reference.sh` for GTK and Qt.
- **`scripts/checked.sh`** remembers which state of the code has passed all checks. The hook in `scripts/hooks` refuses to push anything else to `main`, and nothing else is packaged or installed.
