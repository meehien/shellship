//! Everything that is not the same in all versions, and why. A version does not decide any of it, and the rest of this crate
//! does not ask which version runs: it asks for one of these by its name (tests/architecture.rs). To make the versions alike
//! in something, remove the entry here, and the compiler names the places.
//! docs/exceptions.md is made from this list.

use shellship_model::options::{self, Row};

use crate::{Front, front};

macro_rules! exceptions {
    ($($group:literal { $($name:ident [$($of:ident)+] $why:literal;)* })*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum Exception { $($(#[doc = $why] $name),*),* }

        impl Exception {
            /// It is for the version that runs.
            pub(crate) fn here(self) -> bool {
                match self { $($(Exception::$name => matches!(front(), $(Front::$of)|+)),*),* }
            }
        }

        /// Group, name, versions and reason.
        #[cfg(test)]
        const ALL: &[(&str, &str, &[Front], &str)] = &[$($(($group, stringify!($name), &[$(Front::$of),+], $why)),*),*];
    };
}

impl Exception {
    pub(crate) fn or<T>(self, this: T, others: T) -> T {
        if self.here() { this } else { others }
    }

    /// One that has an answer for each version.
    pub(crate) fn each<T>(self, gtk: T, qt: T, desktop: T) -> T {
        match front() {
            Front::Gtk => gtk,
            Front::Qt => qt,
            Front::Desktop => desktop,
        }
    }
}

/// The options on a page of the settings. Which of them are only for one version is said where they are defined.
pub(crate) fn options_of(page: &str) -> Vec<Row> {
    options::rows(page, front())
}

pub(crate) fn options_with(text: &str) -> Vec<Row> {
    options::search(text, front())
}

exceptions! {
    "Menus and the toolbar" {
        OwnMenuBarSetting [Gtk] "GNOME's programs have no menu bar, so the setting for it is another one and is off at first.";
        MenuInTitleBar [Gtk] "The menu is always in the title bar, therefore no menu has to offer a way back to it.";
        PicturesInMenus [Qt] "KDE's menus have a picture for each entry.";
        NoReturnInMenus [Qt] "KDE's menus do not say that Return opens a file.";
        ToolbarWindow [Gtk] "GNOME customizes a toolbar in a window of its own; the others in the settings.";
        ToolbarByDragging [Gtk Qt] "The items of the toolbar are dragged to their places; Windows and macOS have lists for them.";
        ToolsAsDrawn [Gtk] "The items to drag look as they do on the toolbar.";
        ToolbarInSettings [Qt] "The items to drag are above the options for the toolbar, and what is done with one is short as they are dragged.";
        SaysHowToolbarReturns [Qt] "KDE's programs say how a hidden bar comes back.";
        OneColumnMenu [Gtk] "The menu of the column titles has one short title and begins with the place of the column.";
    }
    "Pictures" {
        OwnPictures [Gtk Qt] "The desktops of Linux have pictures for places, devices and servers; the program has its own elsewhere.";
        SymbolicPictures [Gtk] "GNOME draws the pictures of its controls in one color, and they have names of their own.";
        KdePictures [Qt] "KDE has colored pictures for these, where the others have lines.";
        PicturesOnButtons [Qt] "KDE's buttons have a picture beside their words.";
        WordsOnButtons [Qt] "KDE's buttons have words where the others have only a picture with a tip.";
        LargeIcons [Qt] "KDE's lists have larger icons where the rows are higher.";
        SizesOfPictures [Gtk] "GTK's lists have the sizes of pictures that GNOME's file manager has, in each of its three views.";
        PictureOfPair [Qt] "KDE has a picture for two folders beside each other.";
    }
    "Colors and sizes" {
        DesktopColors [Qt] "KDE has color schemes for all programs, and one can choose them here.";
        ColorsAsList [Qt] "KDE chooses a color from a list with names.";
        ColorsOfTheme [Gtk] "The colors are below the theme they belong to.";
        PaneSizes [Gtk Qt Desktop] "The sidebar and the panel at the bottom begin with the size that the lists of each toolkit need.";
        OwnColumnWidths [Gtk] "The columns have the widths of GNOME's file manager.";
        RowsByDensity [Gtk] "GTK adds its own space to a row, so its height does not follow the font.";
        SpaceAroundIcons [Gtk] "GTK has a space around the icons of a grid.";
        NarrowLists [Qt] "The lines of Qt's lists have less space at their sides.";
        StripesInTables [Qt] "KDE's tables have the stripes that the lists of files have.";
    }
    "Questions" {
        QuestionsHaveNames [Qt] "A question has a name and a picture beside its heading.";
        QuestionsWithFields [Gtk] "GNOME asks for a name or a password in the same window as yes or no; the message box of Qt has no fields.";
        QuestionWithoutHeading [Desktop] "Windows and macOS have the question as the text, and what is done as the title.";
        YesInQuestions [Qt] "KDE answers a short question with Yes.";
        SafeReturn [Qt] "Return gives the answer that changes nothing.";
        PlainOk [Gtk] "GNOME colors only a button that begins something, not OK or Quit.";
        DangerLast [Gtk] "What cannot be undone has the color and is the last button.";
        SafeHostKey [Gtk Qt] "Only the fingerprint is seen at first, and Return does not trust an unknown server.";
        NoCodeInQuestions [Qt] "The message box of Qt has no text in the font of a terminal.";
        PassingNotice [Gtk Qt] "A notice of ssh does not hold up the other windows.";
        ShortQuestions [Gtk] "A question has a short title and says everything below it.";
        NoticeOfDesktop [Qt] "What has ended is said by the desktop's own notice.";
        SavesInSilence [Qt] "KDE's windows show that something was saved and say only what went wrong.";
    }
    "Windows" {
        ActionFirst [Qt Desktop] "KDE and Windows have the button that does something first and Cancel last; GNOME and macOS have them the other way round.";
        NoCloseButton [Gtk] "The title bar has the button that closes a window, so there is none at the bottom.";
        ChoicesInBars [Gtk] "A choice about a table is in the title bar, and one about a text at the bottom.";
        SignsInTitleBar [Gtk] "The title bar of a list has pictures as buttons.";
        NamesBesideFields [Qt] "KDE's forms have the names in a column beside the fields.";
        NamesInFields [Gtk] "The name of a field is in it while it is empty.";
        PassphraseHints [Gtk Qt Desktop] "The fields for a new passphrase have their names in them, beside them or above them.";
        ResetsInForms [Gtk] "A form can go back to its defaults, as the settings can.";
        StatusKeepsLine [Gtk] "The line below the fields has its place while it is empty.";
        DotsInHints [Qt] "KDE ends a hint in a field with dots.";
        ShortNames [Qt] "A name of a button has no dots where its picture says enough.";
        TabsForPages [Gtk Qt] "Two pages have tabs; Windows and macOS have a list at the side.";
        HeadingAtSide [Qt] "The name of a page is only in the list at the side.";
        PagesBelowEachOther [Qt] "The pages that a search finds are below each other.";
        PagesForMessages [Gtk] "GNOME has a page with a picture, a title and buttons for what went wrong.";
        LogInWindow [Gtk Qt] "The log and what a command prints have a window; Windows and macOS have them in the panel at the bottom.";
        EndInStatus [Gtk] "How a command has ended is at the bottom of its window and not in the text.";
        ShortLog [Gtk] "GTK's view of a text becomes slow with more than 2 MB.";
        ErrorsAsText [Qt] "Errors are a text to select, so there is no button to copy them.";
        ErrorsWithContext [Gtk] "An error of the keyring says what it is about.";
        PreviewAtOnce [Qt] "The window for a preview opens before the file is there.";
        AboutOfKde [Qt] "The window about the program has KDE's layout, with links.";
        BareQuickOpen [Qt] "Quick Open is only the field and the list.";
        QuickOpenAsShown [Gtk] "Quick Open begins with what the lists show, in their order.";
        SumsBelowNames [Gtk] "The checksums are below the names, so that they are never cut.";
        SumsWithResult [Qt] "The checksums have a column that says in words if they are the same.";
        FactsAsRows [Gtk] "Facts are groups of rows, as in GNOME's windows.";
        FactsInForm [Qt] "Facts are a form or a table with titles.";
        KeysAsRows [Gtk] "The SSH keys are rows that open, with their buttons in them.";
        KeyDetailsBelow [Qt] "The table of SSH keys has two columns, and the rest is below the name.";
        TrashAlone [Qt] "What removes a key stands alone in the menu.";
        ButtonsBelowStore [Desktop] "The buttons of the key store have a line of their own, because the rows have little room.";
        WorkspacesAsRows [Gtk] "The workspaces are rows with their buttons, and a field for a new one.";
        WorkspacesByName [Qt] "The list of workspaces has only their names.";
        ColumnsInOrder [Gtk] "The columns are one list that is brought into order.";
        RowsOpen [Gtk] "A row opens its form when it is pressed, and what adds one is a sign beside the title.";
        ListsAsTables [Qt] "Columns, commands and editors are tables with buttons.";
        SettingsMadeAnew [Gtk] "After an import the window with the settings opens again.";
        SettingsFromFirstPage [Qt] "After an import the settings show their first page.";
        KeepsHeight [Gtk] "Get Info keeps the height it has before the permissions are known.";
        ReadingInWords [Qt] "Get Info says in words that it reads the permissions.";
        ReadingWithSign [Desktop] "Get Info has a sign that turns while it reads the permissions.";
        ResultOfPermissions [Gtk Qt Desktop] "The permissions as letters are a note, a value or a row with a title.";
        SaidInForm [Gtk] "What is wrong with the permissions is said below the boxes.";
        ApplyFromStart [Qt] "The button that applies the permissions has its place from the start.";
    }
    "The lists of files" {
        BesideByName [Gtk] "In the view of columns the enclosing folders are by name, however the files are sorted.";
        BesidePlain [Qt] "In the view of columns files and folders are in one order beside the list.";
        OnePictureBeside [Qt] "Beside the list all files have the same picture.";
        WideColumns [Gtk] "The view of columns is wide and scrolls: three enclosing folders, and a folder in the last column opens.";
        UpIsFolder [Gtk] "GNOME gives the row for the enclosing folder the kind Folder.";
        UpCells [Gtk Qt Desktop] "What a file manager says about the enclosing folder: size and kind, only the kind, or nothing.";
        UpInColumns [Gtk] "The row for the enclosing folder is in the view of columns, too.";
        UpIsDim [Gtk] "The row for the enclosing folder is dim and has no tip.";
        FewerKinds [Gtk] "GNOME names an unknown kind of file with fewer words.";
        LoadsInSilence [Qt] "A list stays as it is until loading takes a moment.";
        WordsAreCovered [Qt] "Another kind of list covers the words about an empty folder.";
        NothingPicked [Qt] "No row is marked before the user has chosen one.";
        TipsWithoutName [Gtk] "GTK shows a name that is cut by itself, so a tip says only what the row does not.";
        CountsWhileLoading [Qt] "The status bar counts the list while the next folder loads.";
        CountsFiltered [Qt] "The status bar also counts what a filter or a tag leaves out.";
        NoSizeOfNothing [Gtk] "The status bar leaves out a size of nothing.";
        EmptyOnlyAlone [Gtk] "A folder is called empty only where the enclosing one is not in the list.";
        HomeAsTilde [Gtk] "GNOME writes ~ for the home folder.";
        NoServerInPath [Qt] "The path of a new connection is ~, as the tab has the name of the server.";
        FolderInCaption [Desktop] "The title of the window has the folder, because the taskbar shows it.";
    }
    "Jobs" {
        ChoiceForThen [Gtk Qt] "What comes after the last job is a choice below the list; Windows and macOS have a button for it.";
        FirstJobInStatusBar [Gtk] "The status bar has the first job with its buttons.";
        JobsCounted [Qt] "The status bar counts the jobs that are left and says how much of all is done.";
        FullBarWhenDone [Qt] "The bar of a job stays and is full at the end, as all lines have the same height.";
        StateInWords [Qt] "The picture of a job says what is done, and its text how it ended.";
    }
    "Keyboard and mouse" {
        ToastTime [Qt] "A message stays for six seconds, as KDE's do.";
        NewTabTakesKeys [Qt] "A new tab takes the keyboard.";
        GtkMovesKeys [Gtk] "The keyboard goes only where GTK takes it.";
        FilterTakesFirst [Gtk] "The first file that a filter finds is always selected.";
        SidebarHasKeys [Qt] "The sidebar has the keyboard after a click, as all lists of KDE.";
        CtrlWalks [Gtk] "Ctrl and an arrow key move without selecting, as in all lists of GTK.";
        NoKeysInColumns [Gtk] "Left and Right are left to GTK in the view of columns.";
    }
}

/// What a version leaves out of a value that it draws: version, value and field, and why. It has the field as `field: _` where it
/// takes the value apart.
#[cfg(test)]
const NOT_DRAWN: &[(&str, &str, &str)] = &[
    // (version's crate, "Row.badges", reason)
    ("shellship-qt", "Drag", "Qt draws what is dragged itself, also outside the window."),
    ("shellship-qt", "Badge", "Only GNOME's rows of keys have badges; here the keys are a table."),
    ("shellship-qt", "Pane.name_width", "Qt's list gives the column with the names all that the others leave."),
    ("shellship-qt", "Row.at", "Only GNOME has a row in the title bar or at the bottom."),
    ("shellship-qt", "Row.badges", "Only GNOME's rows of keys have badges; here the keys are a table."),
    ("shellship-qt", "Row.warns", "The problem stands in the line of the status, where the fields do not move."),
    ("shellship-qt", "Row.opens", "The lists of keys, commands and workspaces are tables here, and a line opens with a double click."),
    ("shellship-qt", "Frame.bar", "Only GNOME has buttons in the title bar."),
    ("shellship-qt", "Job.stage", "The text says how a transfer stands."),
    ("shellship-qt", "Panel.closes", "The only panel is that of the transfers, and the status bar shows and hides it."),
    ("shellship-qt", "Panel.kind", "The only panel is that of the transfers."),
    ("shellship-qt", "Bottom.log", "The log and what a command prints have windows of their own."),
    ("shellship-qt", "Bottom.log_tick", "The log and what a command prints have windows of their own."),
    ("shellship-qt", "Summary.summary_part", "The status bar only counts the transfers, and each has its row in the panel."),
    ("shellship-qt", "Summary.icon", "The status bar only counts the transfers, and each has its row in the panel."),
    ("shellship-qt", "Summary.status", "The status bar only counts the transfers, and each has its row in the panel."),
    ("shellship-qt", "Summary.queue", "The status bar only counts the transfers, and each has its row in the panel."),
    ("shellship-qt", "Summary.busy", "The status bar only counts the transfers, and each has its row in the panel."),
    ("shellship-qt", "Summary.pause", "The status bar only counts the transfers, and each has its row in the panel."),
    ("shellship-qt", "Summary.bad", "The button for what is kept in sync has the picture of a warning then."),
    ("shellship-qt", "Theme.dark", "KDE's style draws this from the color scheme that the theme gives it."),
    ("shellship-qt", "Theme.card", "KDE's style draws this from the color scheme that the theme gives it."),
    ("shellship-qt", "Theme.border", "KDE's style draws this from the color scheme that the theme gives it."),
    ("shellship-qt", "Theme.faint", "KDE's style draws this from the color scheme that the theme gives it."),
    ("shellship-qt", "Theme.hover", "KDE's style draws this from the color scheme that the theme gives it."),
    ("shellship-qt", "Theme.tint_strong", "KDE's style draws this from the color scheme that the theme gives it."),
    ("shellship-qt", "Theme.trough", "KDE's style draws this from the color scheme that the theme gives it."),
    ("shellship-qt", "Theme.small", "KDE's style draws this from the color scheme that the theme gives it."),
    ("shellship-app", "Bottom.log", "The log is a window of its own."),
    ("shellship-app", "Bottom.log_tick", "The log is a window of its own, which follows its end by itself."),
    ("shellship-app", "Panel.closes", "Only the panel of the transfers exists, and the status bar opens and closes it."),
    ("shellship-app", "Panel.kind", "Only the panel of the transfers exists: the log is a window."),
    ("shellship-app", "Bars.menu_titles", "GTK makes the menu bar with its titles from the menus themselves."),
    ("shellship-app", "Frame.form", "Libadwaita has one kind of form: rows in groups."),
    ("shellship-app", "Side.on", "GTK has the selected line itself."),
    ("shellship-app", "Side.sign", "The state of a server is a dot in its color."),
    ("shellship-app", "Line.selected", "GTK has the selected lines in the model of the list."),
    ("shellship-app", "Line.current", "GTK draws the line with the keyboard itself."),
    ("shellship-app", "Entry.current", "GTK draws the row with the keyboard itself."),
    ("shellship-app", "Row.colours", "The colors to choose from are buttons beside the one that is chosen."),
    ("shellship-app", "Row.lines", "No row has a table in it: the lists are groups of rows."),
    ("shellship-app", "Theme.font", "The size of the text is the desktop's, which GTK follows itself."),
    ("shellship-app", "Theme.small", "The style of small texts is GTK's own."),
    ("shellship-app", "Theme.mono", "The style sheet names the desktop's font for code."),
    ("shellship-app", "Theme.window", "The style sheet has it as a variable."),
    ("shellship-app", "Theme.list", "The style sheet has it as a variable."),
    ("shellship-app", "Theme.toolbar", "The style sheet has it as a variable."),
    ("shellship-app", "Theme.sidebar", "The style sheet has it as a variable."),
    ("shellship-app", "Theme.popover", "The style sheet has it as a variable."),
    ("shellship-app", "Theme.card", "The style sheet has it as a variable."),
    ("shellship-app", "Theme.accent", "The style sheet has it as a variable."),
    ("shellship-app", "Theme.accent_text", "The style sheet has it as a variable."),
    ("shellship-app", "Theme.on_accent", "The style sheet has it as a variable."),
    ("shellship-app", "Theme.border", "The style sheet has it as a variable."),
    ("shellship-app", "Theme.zebra", "The style sheet has it as a variable."),
    ("shellship-app", "Theme.secondary", "The style sheet has it as a variable."),
    ("shellship-app", "Theme.faint", "The style sheet has it as a variable."),
    ("shellship-app", "Theme.bar", "The style sheet has it as a variable."),
    ("shellship-app", "Theme.line", "The style sheet has it as a variable."),
    ("shellship-app", "Theme.other_selection", "The style sheet has it as a variable."),
    ("shellship-app", "Theme.icon", "The style sheet has it as a variable."),
    ("shellship-app", "Theme.hover", "The style sheet has it as a variable."),
    ("shellship-app", "Theme.tint", "The style sheet has it as a variable."),
    ("shellship-app", "Theme.tint_strong", "The style sheet has it as a variable."),
    ("shellship-app", "Theme.tab", "The style sheet has it as a variable."),
    ("shellship-app", "Theme.panel", "The style sheet has it as a variable."),
    ("shellship-app", "Theme.trough", "The style sheet has it as a variable."),
    ("shellship-app", "Theme.folder", "The picture of a folder is a file in this color."),
    ("shellship-desktop", "Column.cut", "Slint cuts a text only at its end."),
    ("shellship-desktop", "Bottom.then", "A button of the panel opens a menu for what comes after the last job."),
    ("shellship-desktop", "Then", "A button of the panel opens a menu for what comes after the last job."),
    ("shellship-desktop", "Row.tools", "The items of the toolbar are rows with their buttons."),
    ("shellship-desktop", "Row.lines", "Lists in the settings are rows with their buttons, and no tables."),
    ("shellship-desktop", "Row.colours", "The menu with the choices of a color shows them itself."),
    ("shellship-desktop", "Row.at", "A choice is always among the rows, and never in the title bar."),
    ("shellship-desktop", "Row.opens", "A row has a button for each thing it can do, so pressing the row itself opens nothing."),
    ("shellship-desktop", "Frame.kind", "It is known before the content is drawn: it says which window the content is in."),
    ("shellship-desktop", "Frame.over", "It is known before the content is drawn: it says which window the content is in."),
    ("shellship-desktop", "Frame.bar", "The title bar has no buttons but those of the system."),
    ("shellship-desktop", "Frame.tabs", "The list at the side is always at the side."),
    ("shellship-desktop", "Frame.log", "The log and what a command prints are in the panel at the bottom."),
    ("shellship-desktop", "Frame.form", "All forms are rows with the title at one side."),
    ("shellship-desktop", "Frame.below", "Nothing is below the lines of a table but the buttons."),
    ("shellship-desktop", "Summary.icon", "The status bar has the number of transfers, and the panel their pictures."),
    ("shellship-desktop", "Summary.status", "The panel says how far each transfer is."),
    ("shellship-desktop", "Summary.queue", "The panel says what waits or went wrong."),
    ("shellship-desktop", "Summary.pause", "The panel has the buttons to pause and to resume."),
    ("shellship-desktop", "Job.stage", "The picture, the text and the color of a transfer say it already."),
    ("shellship-desktop", "Theme.desktop_icons", "Windows and macOS have no icon theme to take pictures from."),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    /// The names of the values in draw.rs, and what each version takes apart: "Row" and "Row.badges" for one that is left out.
    fn taken(version: &str) -> (BTreeSet<String>, BTreeSet<String>) {
        let (mut whole, mut out) = (BTreeSet::new(), BTreeSet::new());
        let mut left: Vec<PathBuf> = vec![Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join(version).join("src")];
        while let Some(at) = left.pop() {
            if at.is_dir() {
                left.extend(std::fs::read_dir(at).unwrap().map(|e| e.unwrap().path()));
                continue;
            }
            let text = std::fs::read_to_string(&at).unwrap_or_default();
            for (end, _) in text.match_indices("made: _") {
                let begin = text[..end].rfind('{').unwrap();
                let name = text[..begin].trim_end().rsplit([' ', ':', '(', '&', '|', '\n']).next().unwrap().to_string();
                let fields = &text[begin + 1..end];
                assert!(!fields.contains(".."), "{}: {name} is not taken whole", at.display());
                out.extend(fields.split(',').filter_map(|f| f.trim().strip_suffix(": _")).map(|f| format!("{name}.{}", f.trim())));
                whole.insert(name);
            }
        }
        (whole, out)
    }

    /// Each value is taken apart whole at least once in each version, so that the compiler knows of a field that is forgotten.
    #[test]
    fn a_version_draws_everything() {
        let source = include_str!("draw.rs");
        let mut faults = Vec::new();
        let mut values = Vec::new();
        for part in source.split("drawn! {").skip(1) {
            let part = &part[..part.find("\n}").unwrap()];
            values.extend(part.lines().filter(|l| l.starts_with("    ") && !l.starts_with("     ") && l.contains(" {")).map(|l| l.trim().split(' ').next().unwrap()));
        }
        assert!(values.len() > 25, "{values:?}");
        for version in ["shellship-app", "shellship-qt", "shellship-desktop"] {
            let (whole, out) = taken(version);
            let known: BTreeSet<String> = NOT_DRAWN.iter().filter(|(v, _, _)| *v == version).map(|(_, f, _)| f.to_string()).collect();
            faults.extend(values.iter().filter(|v| !whole.contains(**v) && !known.contains(**v)).map(|v| format!("{version} never takes {v} whole")));
            faults.extend(out.difference(&known).map(|f| format!("{version} leaves out {f} without a reason")));
            faults.extend(known.iter().filter(|k| k.contains('.')).filter(|k| !out.contains(*k)).map(|f| format!("{version} draws {f}: remove its reason")));
        }
        assert!(faults.is_empty(), "\n{}", faults.join("\n"));
    }

    /// The list for people. `ACCEPT=1` writes it.
    #[test]
    fn the_document_is_this_list() {
        let mut text = String::from("# Where the versions are different\n\nAll versions of ShellShip have the same windows, words and behaviour. The entries below are the only exceptions, because each desktop has its own conventions and toolkit. This file is made from `crates/shellship-ui/src/exceptions.rs`, therefore it always has all of them (the test of that file writes it with `ACCEPT=1`).\n");
        let mut last = "";
        for (group, name, of, why) in ALL {
            if *group != last {
                text += &format!("\n## {group}\n\n| Exception | For | Reason |\n|---|---|---|\n");
                last = group;
            }
            let of: Vec<_> = of.iter().map(|f| match f {
                Front::Gtk => "GTK",
                Front::Qt => "Qt",
                Front::Desktop => "Windows, macOS",
            }).collect();
            text += &format!("| `{name}` | {} | {why} |\n", if of.len() == 3 { "each its own".into() } else { of.join(", ") });
        }
        text += "\n## What a version leaves out\n\n| Part | For | Reason |\n|---|---|---|\n";
        for (version, field, why) in NOT_DRAWN {
            let version = match *version {
                "shellship-app" => "GTK",
                "shellship-qt" => "Qt",
                _ => "Windows, macOS",
            };
            text += &format!("| `{field}` | {version} | {why} |\n");
        }
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/exceptions.md");
        if std::env::var_os("ACCEPT").is_some() {
            std::fs::write(file, &text).unwrap();
        }
        assert!(std::fs::read_to_string(file).unwrap_or_default().replace("\r\n", "\n") == text, "docs/exceptions.md is not the list any more: ACCEPT=1");
    }
}
