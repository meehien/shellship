# Where the versions are different

All versions of ShellShip have the same windows, words and behaviour. The entries below are the only exceptions, because each desktop has its own conventions and toolkit. This file is made from `crates/shellship-ui/src/exceptions.rs`, therefore it always has all of them (the test of that file writes it with `ACCEPT=1`).

## Menus and the toolbar

| Exception | For | Reason |
|---|---|---|
| `OwnMenuBarSetting` | GTK | GNOME's programs have no menu bar, so the setting for it is another one and is off at first. |
| `MenuInTitleBar` | GTK | The menu is always in the title bar, therefore no menu has to offer a way back to it. |
| `PicturesInMenus` | Qt | KDE's menus have a picture for each entry. |
| `NoReturnInMenus` | Qt | KDE's menus do not say that Return opens a file. |
| `ToolbarWindow` | GTK | GNOME customizes a toolbar in a window of its own; the others in the settings. |
| `ToolbarByDragging` | GTK, Qt | The items of the toolbar are dragged to their places; Windows and macOS have lists for them. |
| `ToolsAsDrawn` | GTK | The items to drag look as they do on the toolbar. |
| `ToolbarInSettings` | Qt | The items to drag are above the options for the toolbar, and what is done with one is short as they are dragged. |
| `SaysHowToolbarReturns` | Qt | KDE's programs say how a hidden bar comes back. |
| `OneColumnMenu` | GTK | The menu of the column titles has one short title and begins with the place of the column. |

## Pictures

| Exception | For | Reason |
|---|---|---|
| `OwnPictures` | GTK, Qt | The desktops of Linux have pictures for places, devices and servers; the program has its own elsewhere. |
| `SymbolicPictures` | GTK | GNOME draws the pictures of its controls in one color, and they have names of their own. |
| `KdePictures` | Qt | KDE has colored pictures for these, where the others have lines. |
| `PicturesOnButtons` | Qt | KDE's buttons have a picture beside their words. |
| `WordsOnButtons` | Qt | KDE's buttons have words where the others have only a picture with a tip. |
| `LargeIcons` | Qt | KDE's lists have larger icons where the rows are higher. |
| `SizesOfPictures` | GTK | GTK's lists have the sizes of pictures that GNOME's file manager has, in each of its three views. |
| `PictureOfPair` | Qt | KDE has a picture for two folders beside each other. |

## Colors and sizes

| Exception | For | Reason |
|---|---|---|
| `DesktopColors` | Qt | KDE has color schemes for all programs, and one can choose them here. |
| `ColorsAsList` | Qt | KDE chooses a color from a list with names. |
| `ColorsOfTheme` | GTK | The colors are below the theme they belong to. |
| `PaneSizes` | each its own | The sidebar and the panel at the bottom begin with the size that the lists of each toolkit need. |
| `OwnColumnWidths` | GTK | The columns have the widths of GNOME's file manager. |
| `RowsByDensity` | GTK | GTK adds its own space to a row, so its height does not follow the font. |
| `SpaceAroundIcons` | GTK | GTK has a space around the icons of a grid. |
| `NarrowLists` | Qt | The lines of Qt's lists have less space at their sides. |
| `StripesInTables` | Qt | KDE's tables have the stripes that the lists of files have. |

## Questions

| Exception | For | Reason |
|---|---|---|
| `QuestionsHaveNames` | Qt | A question has a name and a picture beside its heading. |
| `QuestionsWithFields` | GTK | GNOME asks for a name or a password in the same window as yes or no; the message box of Qt has no fields. |
| `QuestionWithoutHeading` | Windows, macOS | Windows and macOS have the question as the text, and what is done as the title. |
| `YesInQuestions` | Qt | KDE answers a short question with Yes. |
| `SafeReturn` | Qt | Return gives the answer that changes nothing. |
| `PlainOk` | GTK | GNOME colors only a button that begins something, not OK or Quit. |
| `DangerLast` | GTK | What cannot be undone has the color and is the last button. |
| `SafeHostKey` | GTK, Qt | Only the fingerprint is seen at first, and Return does not trust an unknown server. |
| `NoCodeInQuestions` | Qt | The message box of Qt has no text in the font of a terminal. |
| `PassingNotice` | GTK, Qt | A notice of ssh does not hold up the other windows. |
| `ShortQuestions` | GTK | A question has a short title and says everything below it. |
| `NoticeOfDesktop` | Qt | What has ended is said by the desktop's own notice. |
| `SavesInSilence` | Qt | KDE's windows show that something was saved and say only what went wrong. |

## Windows

| Exception | For | Reason |
|---|---|---|
| `ActionFirst` | Qt, Windows, macOS | KDE and Windows have the button that does something first and Cancel last; GNOME and macOS have them the other way round. |
| `NoCloseButton` | GTK | The title bar has the button that closes a window, so there is none at the bottom. |
| `ChoicesInBars` | GTK | A choice about a table is in the title bar, and one about a text at the bottom. |
| `SignsInTitleBar` | GTK | The title bar of a list has pictures as buttons. |
| `NamesBesideFields` | Qt | KDE's forms have the names in a column beside the fields. |
| `NamesInFields` | GTK | The name of a field is in it while it is empty. |
| `PassphraseHints` | each its own | The fields for a new passphrase have their names in them, beside them or above them. |
| `ResetsInForms` | GTK | A form can go back to its defaults, as the settings can. |
| `StatusKeepsLine` | GTK | The line below the fields has its place while it is empty. |
| `DotsInHints` | Qt | KDE ends a hint in a field with dots. |
| `ShortNames` | Qt | A name of a button has no dots where its picture says enough. |
| `TabsForPages` | GTK, Qt | Two pages have tabs; Windows and macOS have a list at the side. |
| `HeadingAtSide` | Qt | The name of a page is only in the list at the side. |
| `PagesBelowEachOther` | Qt | The pages that a search finds are below each other. |
| `PagesForMessages` | GTK | GNOME has a page with a picture, a title and buttons for what went wrong. |
| `LogInWindow` | GTK, Qt | The log and what a command prints have a window; Windows and macOS have them in the panel at the bottom. |
| `EndInStatus` | GTK | How a command has ended is at the bottom of its window and not in the text. |
| `ShortLog` | GTK | GTK's view of a text becomes slow with more than 2 MB. |
| `ErrorsAsText` | Qt | Errors are a text to select, so there is no button to copy them. |
| `ErrorsWithContext` | GTK | An error of the keyring says what it is about. |
| `PreviewAtOnce` | Qt | The window for a preview opens before the file is there. |
| `AboutOfKde` | Qt | The window about the program has KDE's layout, with links. |
| `BareQuickOpen` | Qt | Quick Open is only the field and the list. |
| `QuickOpenAsShown` | GTK | Quick Open begins with what the lists show, in their order. |
| `SumsBelowNames` | GTK | The checksums are below the names, so that they are never cut. |
| `SumsWithResult` | Qt | The checksums have a column that says in words if they are the same. |
| `FactsAsRows` | GTK | Facts are groups of rows, as in GNOME's windows. |
| `FactsInForm` | Qt | Facts are a form or a table with titles. |
| `KeysAsRows` | GTK | The SSH keys are rows that open, with their buttons in them. |
| `KeyDetailsBelow` | Qt | The table of SSH keys has two columns, and the rest is below the name. |
| `TrashAlone` | Qt | What removes a key stands alone in the menu. |
| `ButtonsBelowStore` | Windows, macOS | The buttons of the key store have a line of their own, because the rows have little room. |
| `WorkspacesAsRows` | GTK | The workspaces are rows with their buttons, and a field for a new one. |
| `WorkspacesByName` | Qt | The list of workspaces has only their names. |
| `ColumnsInOrder` | GTK | The columns are one list that is brought into order. |
| `RowsOpen` | GTK | A row opens its form when it is pressed, and what adds one is a sign beside the title. |
| `ListsAsTables` | Qt | Columns, commands and editors are tables with buttons. |
| `SettingsMadeAnew` | GTK | After an import the window with the settings opens again. |
| `SettingsFromFirstPage` | Qt | After an import the settings show their first page. |
| `KeepsHeight` | GTK | Get Info keeps the height it has before the permissions are known. |
| `ReadingInWords` | Qt | Get Info says in words that it reads the permissions. |
| `ReadingWithSign` | Windows, macOS | Get Info has a sign that turns while it reads the permissions. |
| `ResultOfPermissions` | each its own | The permissions as letters are a note, a value or a row with a title. |
| `SaidInForm` | GTK | What is wrong with the permissions is said below the boxes. |
| `ApplyFromStart` | Qt | The button that applies the permissions has its place from the start. |

## The lists of files

| Exception | For | Reason |
|---|---|---|
| `BesideByName` | GTK | In the view of columns the enclosing folders are by name, however the files are sorted. |
| `BesidePlain` | Qt | In the view of columns files and folders are in one order beside the list. |
| `OnePictureBeside` | Qt | Beside the list all files have the same picture. |
| `WideColumns` | GTK | The view of columns is wide and scrolls: three enclosing folders, and a folder in the last column opens. |
| `UpIsFolder` | GTK | GNOME gives the row for the enclosing folder the kind Folder. |
| `UpCells` | each its own | What a file manager says about the enclosing folder: size and kind, only the kind, or nothing. |
| `UpInColumns` | GTK | The row for the enclosing folder is in the view of columns, too. |
| `UpIsDim` | GTK | The row for the enclosing folder is dim and has no tip. |
| `FewerKinds` | GTK | GNOME names an unknown kind of file with fewer words. |
| `LoadsInSilence` | Qt | A list stays as it is until loading takes a moment. |
| `WordsAreCovered` | Qt | Another kind of list covers the words about an empty folder. |
| `NothingPicked` | Qt | No row is marked before the user has chosen one. |
| `TipsWithoutName` | GTK | GTK shows a name that is cut by itself, so a tip says only what the row does not. |
| `CountsWhileLoading` | Qt | The status bar counts the list while the next folder loads. |
| `CountsFiltered` | Qt | The status bar also counts what a filter or a tag leaves out. |
| `NoSizeOfNothing` | GTK | The status bar leaves out a size of nothing. |
| `EmptyOnlyAlone` | GTK | A folder is called empty only where the enclosing one is not in the list. |
| `HomeAsTilde` | GTK | GNOME writes ~ for the home folder. |
| `NoServerInPath` | Qt | The path of a new connection is ~, as the tab has the name of the server. |
| `FolderInCaption` | Windows, macOS | The title of the window has the folder, because the taskbar shows it. |

## Jobs

| Exception | For | Reason |
|---|---|---|
| `ChoiceForThen` | GTK, Qt | What comes after the last job is a choice below the list; Windows and macOS have a button for it. |
| `FirstJobInStatusBar` | GTK | The status bar has the first job with its buttons. |
| `JobsCounted` | Qt | The status bar counts the jobs that are left and says how much of all is done. |
| `FullBarWhenDone` | Qt | The bar of a job stays and is full at the end, as all lines have the same height. |
| `StateInWords` | Qt | The picture of a job says what is done, and its text how it ended. |

## Keyboard and mouse

| Exception | For | Reason |
|---|---|---|
| `ToastTime` | Qt | A message stays for six seconds, as KDE's do. |
| `NewTabTakesKeys` | Qt | A new tab takes the keyboard. |
| `GtkMovesKeys` | GTK | The keyboard goes only where GTK takes it. |
| `FilterTakesFirst` | GTK | The first file that a filter finds is always selected. |
| `SidebarHasKeys` | Qt | The sidebar has the keyboard after a click, as all lists of KDE. |
| `CtrlWalks` | GTK | Ctrl and an arrow key move without selecting, as in all lists of GTK. |
| `NoKeysInColumns` | GTK | Left and Right are left to GTK in the view of columns. |

## What a version leaves out

| Part | For | Reason |
|---|---|---|
| `Drag` | Qt | Qt draws what is dragged itself, also outside the window. |
| `Badge` | Qt | Only GNOME's rows of keys have badges; here the keys are a table. |
| `Pane.name_width` | Qt | Qt's list gives the column with the names all that the others leave. |
| `Row.at` | Qt | Only GNOME has a row in the title bar or at the bottom. |
| `Row.badges` | Qt | Only GNOME's rows of keys have badges; here the keys are a table. |
| `Row.warns` | Qt | The problem stands in the line of the status, where the fields do not move. |
| `Row.opens` | Qt | The lists of keys, commands and workspaces are tables here, and a line opens with a double click. |
| `Frame.bar` | Qt | Only GNOME has buttons in the title bar. |
| `Job.stage` | Qt | The text says how a transfer stands. |
| `Panel.closes` | Qt | The only panel is that of the transfers, and the status bar shows and hides it. |
| `Panel.kind` | Qt | The only panel is that of the transfers. |
| `Bottom.log` | Qt | The log and what a command prints have windows of their own. |
| `Bottom.log_tick` | Qt | The log and what a command prints have windows of their own. |
| `Summary.summary_part` | Qt | The status bar only counts the transfers, and each has its row in the panel. |
| `Summary.icon` | Qt | The status bar only counts the transfers, and each has its row in the panel. |
| `Summary.status` | Qt | The status bar only counts the transfers, and each has its row in the panel. |
| `Summary.queue` | Qt | The status bar only counts the transfers, and each has its row in the panel. |
| `Summary.busy` | Qt | The status bar only counts the transfers, and each has its row in the panel. |
| `Summary.pause` | Qt | The status bar only counts the transfers, and each has its row in the panel. |
| `Summary.bad` | Qt | The button for what is kept in sync has the picture of a warning then. |
| `Theme.dark` | Qt | KDE's style draws this from the color scheme that the theme gives it. |
| `Theme.card` | Qt | KDE's style draws this from the color scheme that the theme gives it. |
| `Theme.border` | Qt | KDE's style draws this from the color scheme that the theme gives it. |
| `Theme.faint` | Qt | KDE's style draws this from the color scheme that the theme gives it. |
| `Theme.hover` | Qt | KDE's style draws this from the color scheme that the theme gives it. |
| `Theme.tint_strong` | Qt | KDE's style draws this from the color scheme that the theme gives it. |
| `Theme.trough` | Qt | KDE's style draws this from the color scheme that the theme gives it. |
| `Theme.small` | Qt | KDE's style draws this from the color scheme that the theme gives it. |
| `Bottom.log` | GTK | The log is a window of its own. |
| `Bottom.log_tick` | GTK | The log is a window of its own, which follows its end by itself. |
| `Panel.closes` | GTK | Only the panel of the transfers exists, and the status bar opens and closes it. |
| `Panel.kind` | GTK | Only the panel of the transfers exists: the log is a window. |
| `Bars.menu_titles` | GTK | GTK makes the menu bar with its titles from the menus themselves. |
| `Frame.form` | GTK | Libadwaita has one kind of form: rows in groups. |
| `Side.on` | GTK | GTK has the selected line itself. |
| `Side.sign` | GTK | The state of a server is a dot in its color. |
| `Line.selected` | GTK | GTK has the selected lines in the model of the list. |
| `Line.current` | GTK | GTK draws the line with the keyboard itself. |
| `Entry.current` | GTK | GTK draws the row with the keyboard itself. |
| `Row.colours` | GTK | The colors to choose from are buttons beside the one that is chosen. |
| `Row.lines` | GTK | No row has a table in it: the lists are groups of rows. |
| `Theme.font` | GTK | The size of the text is the desktop's, which GTK follows itself. |
| `Theme.small` | GTK | The style of small texts is GTK's own. |
| `Theme.mono` | GTK | The style sheet names the desktop's font for code. |
| `Theme.window` | GTK | The style sheet has it as a variable. |
| `Theme.list` | GTK | The style sheet has it as a variable. |
| `Theme.toolbar` | GTK | The style sheet has it as a variable. |
| `Theme.sidebar` | GTK | The style sheet has it as a variable. |
| `Theme.popover` | GTK | The style sheet has it as a variable. |
| `Theme.card` | GTK | The style sheet has it as a variable. |
| `Theme.accent` | GTK | The style sheet has it as a variable. |
| `Theme.accent_text` | GTK | The style sheet has it as a variable. |
| `Theme.on_accent` | GTK | The style sheet has it as a variable. |
| `Theme.border` | GTK | The style sheet has it as a variable. |
| `Theme.zebra` | GTK | The style sheet has it as a variable. |
| `Theme.secondary` | GTK | The style sheet has it as a variable. |
| `Theme.faint` | GTK | The style sheet has it as a variable. |
| `Theme.bar` | GTK | The style sheet has it as a variable. |
| `Theme.line` | GTK | The style sheet has it as a variable. |
| `Theme.other_selection` | GTK | The style sheet has it as a variable. |
| `Theme.icon` | GTK | The style sheet has it as a variable. |
| `Theme.hover` | GTK | The style sheet has it as a variable. |
| `Theme.tint` | GTK | The style sheet has it as a variable. |
| `Theme.tint_strong` | GTK | The style sheet has it as a variable. |
| `Theme.tab` | GTK | The style sheet has it as a variable. |
| `Theme.panel` | GTK | The style sheet has it as a variable. |
| `Theme.trough` | GTK | The style sheet has it as a variable. |
| `Theme.folder` | GTK | The picture of a folder is a file in this color. |
| `Column.cut` | Windows, macOS | Slint cuts a text only at its end. |
| `Bottom.then` | Windows, macOS | A button of the panel opens a menu for what comes after the last job. |
| `Then` | Windows, macOS | A button of the panel opens a menu for what comes after the last job. |
| `Row.tools` | Windows, macOS | The items of the toolbar are rows with their buttons. |
| `Row.lines` | Windows, macOS | Lists in the settings are rows with their buttons, and no tables. |
| `Row.colours` | Windows, macOS | The menu with the choices of a color shows them itself. |
| `Row.at` | Windows, macOS | A choice is always among the rows, and never in the title bar. |
| `Row.opens` | Windows, macOS | A row has a button for each thing it can do, so pressing the row itself opens nothing. |
| `Frame.kind` | Windows, macOS | It is known before the content is drawn: it says which window the content is in. |
| `Frame.over` | Windows, macOS | It is known before the content is drawn: it says which window the content is in. |
| `Frame.bar` | Windows, macOS | The title bar has no buttons but those of the system. |
| `Frame.tabs` | Windows, macOS | The list at the side is always at the side. |
| `Frame.log` | Windows, macOS | The log and what a command prints are in the panel at the bottom. |
| `Frame.form` | Windows, macOS | All forms are rows with the title at one side. |
| `Frame.below` | Windows, macOS | Nothing is below the lines of a table but the buttons. |
| `Summary.icon` | Windows, macOS | The status bar has the number of transfers, and the panel their pictures. |
| `Summary.status` | Windows, macOS | The panel says how far each transfer is. |
| `Summary.queue` | Windows, macOS | The panel says what waits or went wrong. |
| `Summary.pause` | Windows, macOS | The panel has the buttons to pause and to resume. |
| `Job.stage` | Windows, macOS | The picture, the text and the color of a transfer say it already. |
| `Theme.desktop_icons` | Windows, macOS | Windows and macOS have no icon theme to take pictures from. |
