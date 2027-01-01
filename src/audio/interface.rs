use super::*;
use crate::menu::{
    Menu, Mode, Panel,
    options::{Draft, Edit},
};

#[derive(Message, Clone, Copy)]
pub(crate) enum UiSound {
    Focus,
    Button(Menu),
}

#[derive(Clone, Copy)]
pub(super) struct Screen {
    pub(super) phase: Phase,
    pub(super) frozen: bool,
    lost: bool,
    panel: Panel,
    dialog: bool,
    settings: bool,
    paused: bool,
    map: bool,
    journal: Option<usize>,
    crafting: bool,
    inspecting: Option<u16>,
}

impl Screen {
    pub(super) fn capture(game: &Game, desk: &Desk, draft: Option<&Draft>) -> Self {
        Self {
            phase: game.phase,
            frozen: desk.frozen(),
            lost: desk.mode == Mode::Lost,
            panel: desk.panel,
            dialog: desk.dialog.is_some(),
            settings: draft.is_some(),
            paused: desk.paused,
            map: desk.map_open,
            journal: desk.journal,
            crafting: desk.crafting,
            inspecting: desk.inspecting,
        }
    }

    // At most one interface sound per frame. Keyboard shortcuts and pointer
    // buttons can produce the same transition, and a rebuild is not input.
    pub(super) fn feedback(self, old: Self, input: Option<UiSound>) -> Option<(Clip, f32)> {
        use UiSound::*;
        if self.lost && !old.lost {
            return Some((Clip::Reject, 1.));
        }
        if self.phase != old.phase {
            return Some(match self.phase {
                Phase::Briefing | Phase::Over(End::Escape(_)) => (Clip::Bell, 0.9),
                Phase::Playing => (Clip::Confirm, 0.8),
                Phase::Over(End::Down) => (Clip::Fall, 1.),
                Phase::Lobby => (Clip::Back, 0.8),
            });
        }
        if self.journal != old.journal || self.map != old.map {
            return Some((Clip::Page, 0.85));
        }
        if matches!(input, Some(Button(Menu::Craft(_)))) {
            // A valid choice closes the wheel. Only the host's later Craft
            // event can confirm the recipe actually produced an item.
            return self.crafting.then_some((Clip::Reject, 0.85));
        }
        if self.inspecting != old.inspecting && self.inspecting.is_some() {
            return Some((Clip::Search, 0.75));
        }
        if matches!(input, Some(Button(Menu::Accept | Menu::Edit(Edit::Apply)))) {
            return Some((Clip::Confirm, 0.75));
        }
        if self.paused != old.paused
            || self.settings != old.settings
            || self.dialog != old.dialog
            || self.crafting != old.crafting
        {
            let open = self.paused && !old.paused
                || self.settings && !old.settings
                || self.dialog && !old.dialog
                || self.crafting && !old.crafting;
            return Some((if open { Clip::Select } else { Clip::Back }, 0.85));
        }
        if matches!(self.panel, Panel::Lesson(_)) && self.panel != old.panel {
            return Some((Clip::Page, 0.85));
        }
        match input {
            Some(Button(Menu::Back | Menu::Cancel | Menu::Resume | Menu::Lobby)) => {
                Some((Clip::Back, 0.85))
            }
            Some(Button(
                Menu::Item(_) | Menu::Attack | Menu::Interact | Menu::Issue(_) | Menu::Mute,
            )) => None,
            Some(Button(_)) => Some((Clip::Select, 0.85)),
            _ if self.panel != old.panel => Some((Clip::Back, 0.85)),
            Some(Focus) => Some((Clip::Focus, 0.55)),
            None => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opening_the_journal_does_not_freeze_or_double_click_and_wheel_rejection_is_not_crafting() {
        let mut g = Game::lobby();
        g.phase = Phase::Playing;
        let mut desk = Desk::new(Mode::Solo);
        let old = Screen::capture(&g, &desk, None);
        desk.journal = Some(2);
        let book = Screen::capture(&g, &desk, None);
        assert!(!book.frozen);
        let button = Some(UiSound::Button(Menu::OpenJournal));
        assert_eq!(book.feedback(old, button).unwrap().0, Clip::Page);
        assert_eq!(book.feedback(book, None), None);
        desk.journal = None;
        desk.crafting = true;
        let wheel = Screen::capture(&g, &desk, None);
        assert!(wheel.frozen);
        let command = Some(UiSound::Button(Menu::Craft(Supply::Torch)));
        assert_eq!(wheel.feedback(wheel, command).unwrap().0, Clip::Reject);
        assert_eq!(old.feedback(wheel, command), None);
    }
}
