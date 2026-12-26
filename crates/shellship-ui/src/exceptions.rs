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
        QuestionsAreWindows [Qt] "A question is a window with a name, a picture and a heading.";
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
        NoCloseButton [Gtk] "The title bar has the button that closes a window, so there is none at the bottom.";
        IconsAtButton [Gtk] "The icons to choose from open at the button that asks for them.";
        WideCommandForm [Gtk] "The form for a command is as wide as the settings.";
        SignsInTitleBar [Gtk] "The title bar of a list has pictures as buttons.";
        NamesBesideFields [Qt] "KDE's forms have the names in a column beside the fields.";
        NamesInFields [Gtk] "The name of a field is in it while it is empty.";
        PassphraseHints [Gtk Qt Desktop] "The fields for a new passphrase have their names in them, beside them or above them.";
        ResetsInForms [Gtk] "A form can go back to its defaults, as the settings can.";
        StatusKeepsLine [Gtk] "The line below the fields has its place while it is empty.";
        DotsInHints [Qt] "KDE ends a hint in a field with dots.";
        ShortNames [Qt] "A name of a button has no dots where its picture says enough.";
        TabsForPages [Qt] "KDE has tabs for two pages; the others have a list at the side.";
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

#[cfg(test)]
mod tests {
    use super::*;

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
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/exceptions.md");
        if std::env::var_os("ACCEPT").is_some() {
            std::fs::write(file, &text).unwrap();
        }
        assert!(std::fs::read_to_string(file).unwrap_or_default().replace("\r\n", "\n") == text, "docs/exceptions.md is not the list any more: ACCEPT=1");
    }
}
