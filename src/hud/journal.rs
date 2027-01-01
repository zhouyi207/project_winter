use super::*;
use std::fmt::{Display as Label, Write};
use winter_controls::Key;
use winter_sim::field::Command;

// Every page is projected from the same snapshot as its prompts. Buttons carry
// the displayed intent, never an index into next frame's (possibly changed) list.
struct Section {
    illustration: usize,
    build: fn(&mut Book, &Game, usize),
    status: fn(&mut String, &Game, usize),
}

pub(super) const TEAM: usize = 1;
pub(super) const TASKS: usize = 2;
pub(super) const EVENTS: usize = 4;
pub(super) const EVAC: usize = 10;
pub(crate) const TABS: [&str; 11] = [
    "搜寻", "队伍", "任务", "战备", "事件", "工坊", "仓储", "建造", "通讯", "议事", "撤离",
];

fn section(index: usize) -> Section {
    let (illustration, build, status): (
        usize,
        fn(&mut Book, &Game, usize),
        fn(&mut String, &Game, usize),
    ) = match index {
        0 => (0, explore::page, explore::status),
        TEAM => (5, scout::page, scout::status),
        TASKS => (1, quest::page, quest::status),
        3 => (4, arsenal::page, arsenal::status),
        EVENTS => (3, fronts::page, fronts::status),
        5 => (4, workshop::page, workshop::status),
        6 => (0, workshop::storage, workshop::status),
        7 => (0, workshop::build, workshop::status),
        8 => (1, social::page, social::status),
        9 => (5, social::council, social::status),
        EVAC => (2, evac::page, evac::status),
        _ => unreachable!(),
    };
    Section {
        illustration,
        build,
        status,
    }
}

#[derive(Default)]
pub(super) struct Entry {
    text: String,
    intent: Option<Command>,
}

const COLUMN: usize = 10;
const ROWS: usize = COLUMN * 2;
#[derive(Default)]
pub(super) struct Labels {
    pub interact: String,
    pub attack: String,
    pub throw: String,
    pub guard: String,
    pub talk: String,
    pub transmit: String,
    pub mark: String,
}

pub(super) struct Book<'a> {
    rows: &'a mut [Entry; ROWS],
    used: usize,
    timers: [Option<(usize, f32)>; 3],
    pub keys: &'a Labels,
}

impl Book<'_> {
    pub(super) fn line(&mut self, label: impl Label) {
        let entry = &mut self.rows[self.used];
        entry.text.clear();
        write!(entry.text, "{label}").unwrap();
        entry.intent = None;
        self.used += 1;
    }

    pub(super) fn timed(&mut self, label: impl Label, left: Option<f32>) {
        if let Some(fraction) = left {
            let slot = self.timers.iter_mut().find(|s| s.is_none()).unwrap();
            *slot = Some((self.used, fraction));
        }
        self.line(label);
    }

    pub(super) fn choice(&mut self, label: impl Label, command: Command) {
        self.line(label);
        self.rows[self.used - 1].intent = Some(command);
    }
}

#[derive(Component)]
pub(super) struct Row {
    index: usize,
    pub intent: Option<Command>,
}
#[derive(Component)]
pub(super) struct RowLabel(usize);
#[derive(Component)]
pub(super) enum Footer {
    Status,
    Vitals,
}
#[derive(Component)]
pub(super) struct AlertRow;
#[derive(Component)]
pub(super) struct Alert(usize);
#[derive(Component)]
pub(super) struct AlertDial(usize);
#[derive(Component)]
pub(super) struct PageDial(usize);

pub(super) fn alerts(ui: &mut ChildSpawnerCommands, k: &Kit, prefs: &Settings) {
    let label = format!("{}   手册", prefs.binding_label(Key::Journal));
    let size = text_size(&label, 142., 17.);
    ui.spawn(k.control(
        middle(rect(26., 106., 164., 40.)),
        Menu::OpenJournal,
        false,
        INK,
        HOVER,
    ))
    .with_child(k.text(label, size, WHITE));
    ui.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(26.),
            top: px(154.),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|list| {
        for (slot, color) in [ICE, AMBER, BLUE, RED, WHITE, ICE, AMBER, WHITE, MINT]
            .into_iter()
            .enumerate()
        {
            // Text must stay a measured leaf. A dial inside the text node
            // would collapse its line box and overlap the following alert.
            let mut row = list.spawn((
                AlertRow,
                Node {
                    display: Display::None,
                    padding: UiRect::axes(px(13), px(5)),
                    ..default()
                },
                BackgroundColor(PANEL),
                Pickable::IGNORE,
            ));
            row.with_child((Alert(slot), k.text("", 15., color)));
            if matches!(slot, 1 | 2) {
                row.with_child((
                    AlertDial(slot),
                    activity::ring(rect(9., 5., 19., 19.), 3., 1., color),
                    Visibility::Hidden,
                ));
            }
        }
    });
}

#[derive(Component)]
pub(super) struct Tab(usize);
#[derive(Component)]
pub(super) struct Heading(Option<usize>);
#[derive(Component)]
pub(super) struct Illustration(usize);

// The cursor belongs to this open book, not the player's next visit. Keep the
// actual command so a moving list cannot retarget a confirmation by row number.
#[derive(Component, Default)]
pub(super) struct Selection {
    focus: Option<(usize, Command)>,
    pointer: Option<Vec2>,
}

impl Selection {
    fn reconcile(&self, entries: &[Entry], new_page: bool) -> Option<(usize, Command)> {
        if new_page {
            return entries
                .iter()
                .enumerate()
                .find_map(|(i, e)| Some((i, e.intent?)));
        }
        let (i, intent) = self.focus?;
        if entries.get(i).is_some_and(|e| e.intent == Some(intent)) {
            return self.focus;
        }
        // Tuning changes the expected dial position, not the direction the
        // player selected. Always send the new snapshot's precondition.
        use winter_sim::quest::Command::Tune;
        entries.iter().enumerate().find_map(|(row, entry)| {
            let next = entry.intent?;
            let same_direction = matches!(
                (intent, next),
                (Command::Quest(Tune { up: a, .. }), Command::Quest(Tune { up: b, .. })) if a == b
            );
            (intent == next || same_direction).then_some((row, next))
        })
    }

    fn step(
        &self,
        choices: impl Iterator<Item = (usize, Command)>,
        down: bool,
    ) -> Option<(usize, Command)> {
        let order = |i| if down { i } else { ROWS - 1 - i };
        choices.min_by_key(|&(i, _)| {
            let rank = order(i);
            (
                self.focus.is_some_and(|(from, _)| rank <= order(from)),
                rank,
            )
        })
    }
}

pub(super) fn input(
    mut desk: ResMut<Desk>,
    game: Res<Game>,
    keys: Single<&ActionState<Key>>,
    window: Single<&Window, With<PrimaryWindow>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut title: Query<(&Heading, &mut Selection)>,
    rows: Query<(&Row, &Hovered)>,
    mut sounds: MessageWriter<UiSound>,
) {
    let Some(page) = desk.journal else { return };
    let Ok((heading, mut selection)) = title.single_mut() else {
        return;
    };
    if game.phase != Phase::Playing || !window.focused || heading.0 != Some(page) {
        return;
    }
    let press = |key| keys.just_pressed(&key);
    if press(Key::Next) || press(Key::Previous) {
        if matches!(desk.click, Some(Menu::Issue(_))) {
            desk.click = None;
        }
        return;
    }
    let pointer = window.cursor_position();
    let moved = selection.pointer != pointer;
    if moved {
        selection.pointer = pointer;
    }
    let choices = || {
        rows.iter()
            .filter_map(|(row, hover)| Some((row.index, row.intent?, hover.get())))
    };
    let up = press(Key::MenuUp);
    let down = press(Key::MenuDown);
    let next = if let Some(Menu::Issue(intent)) = desk.click {
        choices()
            .find(|&(_, cmd, _)| cmd == intent)
            .map(|(i, cmd, _)| (i, cmd))
    } else if desk.click.is_some() || mouse.just_pressed(MouseButton::Left) {
        return;
    } else if up || down {
        if up == down {
            return;
        }
        selection.step(choices().map(|(i, cmd, _)| (i, cmd)), down)
    } else if press(Key::Confirm) {
        if let Some((_, intent)) = selection.focus {
            desk.click = Some(Menu::Issue(intent));
        }
        return;
    } else if moved {
        choices()
            .find(|&(_, _, hovered)| hovered)
            .map(|(i, cmd, _)| (i, cmd))
            .or(selection.focus)
    } else {
        return;
    };
    if next != selection.focus {
        if desk.click.is_none() && next.is_some() && (up || down || selection.focus.is_some()) {
            sounds.write(UiSound::Focus);
        }
        selection.focus = next;
    }
}

// Preserve the panel and its row entities between tabs. Rebuilding the whole
// overlay on every page turn left a frame with neither the HUD nor the book.
pub(super) fn highlight(
    desk: Res<Desk>,
    mut title: Query<&mut Heading>,
    buttons: Query<(&Tab, &Children)>,
    mut labels: Query<&mut TextColor>,
    mut marks: Query<&mut BackgroundColor>,
) {
    let Some(index) = desk.journal else { return };
    let Ok(mut current) = title.single_mut() else {
        return;
    };
    if current.0 == Some(index) {
        return;
    }
    current.0 = Some(index);
    for (button, children) in &buttons {
        let active = button.0 == index;
        labels
            .get_mut(children[0])
            .unwrap()
            .set_if_neq(TextColor(if active { AMBER } else { ICE }));
        marks
            .get_mut(children[1])
            .unwrap()
            .set_if_neq(BackgroundColor(if active { AMBER } else { Color::NONE }));
    }
}

// The paper stops short of the canvas cover. Keep both leaves under the
// same row layout so an action's hit target never moves with its label.
fn spread(panel: &mut ChildSpawnerCommands, k: &Kit) {
    panel.spawn((rect(23., 132., 1154., 518.), BackgroundColor(ICE)));
    panel.spawn((rect(20., 129., 1160., 517.), BackgroundColor(WHITE)));
    for (x, w, strength) in [(582., 36., 0.04), (592., 14., 0.09), (599., 2., 0.24)] {
        panel.spawn((
            rect(x, 129., w, 517.),
            BackgroundColor(INK.with_alpha(strength)),
        ));
    }
    for i in 0..6 {
        panel.spawn((
            Illustration(i),
            k.art(rect(650., 269., 480., 238.), i),
            Visibility::Hidden,
        ));
    }
    // At most three simultaneous timetables, reused across all book tabs.
    for i in 0..3 {
        panel.spawn((
            PageDial(i),
            activity::ring(rect(0., 0., 25., 25.), 4., 1., MINT),
            Visibility::Hidden,
            ZIndex(1),
        ));
    }
    for i in 0..ROWS {
        let x = 36. + (i / COLUMN) as f32 * 584.;
        let y = 149. + (i % COLUMN) as f32 * 48.;
        panel
            .spawn((
                Row {
                    index: i,
                    intent: None,
                },
                Button,
                Hovered::default(),
                Node {
                    padding: UiRect::horizontal(px(16)),
                    align_items: AlignItems::Center,
                    ..rect(x, y, 544., 43.)
                },
                ImageNode::new(k.swipe.clone())
                    .with_mode(NodeImageMode::Stretch)
                    .with_color(Color::NONE),
            ))
            .with_child((
                RowLabel(i),
                Node {
                    border: UiRect::bottom(px(1)),
                    ..default()
                },
                BorderColor::all(Color::NONE),
                k.text("", 18., INK),
            ));
    }
}

pub(super) fn show(ui: &mut ChildSpawnerCommands, k: &Kit, prefs: &Settings) {
    screens::shade(ui);
    ui.spawn(k.plate(size(1200., 728.))).with_children(|panel| {
        panel.spawn(k.icon(34., 23., 34., Glyph::Summit, ICE));
        panel.spawn((
            Heading(None),
            Selection::default(),
            k.heading(82., 15., "野外手册", 32., WHITE),
        ));
        panel.spawn(k.label(896., 28., "未暂停", 16., ICE));
        let close = format!("{}   合上", prefs.binding_label(Key::Journal));
        let close_size = text_size(&close, 150., 17.);
        panel
            .spawn(k.control(
                middle(rect(1000., 18., 168., 44.)),
                Menu::CloseJournal,
                false,
                TILE,
                HOVER,
            ))
            .with_child(k.text(close, close_size, WHITE));
        for (i, name) in TABS.into_iter().enumerate() {
            panel.spawn((
                Tab(i),
                k.tab(
                    rect(28. + 104. * i as f32, 71., 104., 46.),
                    Menu::Journal(i),
                    name,
                    false,
                ),
            ));
        }
        spread(panel, k);
        panel.spawn((Footer::Status, k.label(36., 662., "", 17., WHITE)));
        panel.spawn((
            Footer::Vitals,
            Node {
                position_type: PositionType::Absolute,
                right: px(36),
                top: px(662),
                ..default()
            },
            k.text("", 16., ICE),
        ));
        let hint = format!(
            "{} / {}  翻页       {} / {}  选择       {}  确认",
            prefs.binding_label(Key::Previous),
            prefs.binding_label(Key::Next),
            prefs.binding_label(Key::MenuUp),
            prefs.binding_label(Key::MenuDown),
            prefs.binding_label(Key::Confirm),
        );
        let size = text_size(&hint, 1128., 15.);
        panel.spawn(k.label(36., 692., hint, size, ICE));
    });
}

pub(super) fn paint(
    desk: Res<Desk>,
    game: Res<Game>,
    prefs: Res<Settings>,
    mut entries: Local<[Entry; ROWS]>,
    mut keys: Local<Labels>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut title: Query<(Ref<Heading>, &mut Selection)>,
    mut art: Query<(&Illustration, &mut Visibility, &mut Node), Without<Row>>,
    mut rows: Query<(&mut Row, &mut ImageNode, &mut Node)>,
    mut timers: Query<
        (&PageDial, &mut Visibility, &mut Node, &mut BorderGradient),
        (Without<Row>, Without<Illustration>),
    >,
    mut labels: Query<(
        &RowLabel,
        &mut Text,
        &mut TextFont,
        &mut TextColor,
        &mut BorderColor,
    )>,
    mut footer: Query<(&Footer, &mut Text, &mut TextFont), Without<RowLabel>>,
    mut scratch: Local<String>,
) {
    if prefs.is_changed() || keys.interact.is_empty() {
        *keys = Labels {
            interact: prefs.binding_label(Key::Interact),
            attack: prefs.binding_label(Key::Attack),
            throw: prefs.binding_label(Key::Throw),
            guard: prefs.binding_label(Key::Guard),
            talk: prefs.binding_label(Key::Talk),
            transmit: prefs.binding_label(Key::Transmit),
            mark: prefs.binding_label(Key::Mark),
        };
    }
    let Some(index) = desk.journal else { return };
    let Ok((heading, mut selection)) = title.single_mut() else {
        return;
    };
    let tab = section(index);
    let mut book = Book {
        rows: &mut entries,
        used: 0,
        timers: [None; 3],
        keys: &keys,
    };
    (tab.build)(&mut book, &game, desk.me);
    for (&PageDial(n), mut visible, mut node, gradient) in &mut timers {
        if let Some((i, left)) = book.timers[n] {
            let x = px(540. + (i / COLUMN) as f32 * 584.);
            let y = px(158. + (i % COLUMN) as f32 * 48.);
            if node.left != x || node.top != y {
                node.left = x;
                node.top = y;
            }
            activity::fill(gradient, left, if left < 0.2 { RED } else { MINT });
            visible.set_if_neq(Visibility::Inherited);
        } else {
            visible.set_if_neq(Visibility::Hidden);
        }
    }
    // Match the host's command gate even if we fell while the book was open.
    if !game.active(desk.me) {
        for row in &mut book.rows[..book.used] {
            if !matches!(row.intent, Some(Command::Evac(_))) {
                row.intent = None;
            }
        }
    }
    let focus = selection.reconcile(&book.rows[..book.used], heading.is_changed());
    if heading.is_changed() {
        selection.pointer = window.cursor_position();
    }
    if selection.focus != focus {
        selection.focus = focus;
    }
    // Centre a print in the unused portion of a short right-hand page.
    let lines = book.used.saturating_sub(COLUMN);
    for (&Illustration(i), mut visible, mut node) in &mut art {
        if lines <= 5 && tab.illustration == i {
            visible.set_if_neq(Visibility::Inherited);
            let top = px(269. + lines as f32 * 24.);
            if node.top != top {
                node.top = top;
            }
        } else {
            visible.set_if_neq(Visibility::Hidden);
        }
    }
    for (mut row, mut image, mut node) in &mut rows {
        let i = row.index;
        let display = if i < book.used {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        let intent = if i < book.used {
            book.rows[i].intent
        } else {
            None
        };
        if row.intent != intent {
            row.intent = intent;
        }
        let selected = focus.is_some_and(|(index, _)| i == index);
        let tint = if selected { AMBER } else { Color::NONE };
        if image.color != tint {
            image.color = tint;
        }
    }
    for (&RowLabel(i), mut text, mut font, mut color, mut rule) in &mut labels {
        if i >= book.used {
            continue;
        }
        let entry = &book.rows[i];
        if text.0 != entry.text {
            let max = if i % COLUMN == 0 { 20. } else { 18. };
            let size = TextFont::from_font_size(text_size(&entry.text, 512., max)).font_size;
            if font.font_size != size {
                font.font_size = size;
            }
            text.0.clone_from(&entry.text);
        }
        let action = entry.intent.is_some();
        rule.set_if_neq(BorderColor::all(if action { INK } else { Color::NONE }));
        color.set_if_neq(TextColor(if action || i % COLUMN == 0 {
            INK
        } else {
            TILE
        }));
    }
    for (kind, mut footer, mut font) in &mut footer {
        scratch.clear();
        let (width, max) = match kind {
            Footer::Status => {
                if game.active(desk.me) {
                    (tab.status)(&mut scratch, &game, desk.me);
                } else {
                    evac::status(&mut scratch, &game, desk.me);
                }
                if scratch.is_empty() {
                    mission::clock(&mut scratch, &game);
                }
                (740., 17.)
            }
            Footer::Vitals => {
                let me = &game.players[desk.me];
                write!(
                    scratch,
                    "生命 {:.0}    体温 {:.0}    饱食 {:.0}    空位 {}",
                    me.hp,
                    me.heat,
                    me.food,
                    me.space()
                )
                .unwrap();
                (360., 16.)
            }
        };
        if footer.0 != *scratch {
            let size = TextFont::from_font_size(text_size(&scratch, width, max)).font_size;
            if font.font_size != size {
                font.font_size = size;
            }
            footer.0.clone_from(&scratch);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Command, *};
    use winter_sim::evac::Command::{Next, Previous};

    const A: Command = Command::Evac(Previous);
    const B: Command = Command::Evac(Next);

    #[test]
    fn journal_walks_both_columns_in_reading_order_and_wraps() {
        let mut selection = Selection::default();
        let choices = [(ROWS - 1, B), (3, A)];
        assert_eq!(selection.step(choices.into_iter(), true), Some((3, A)));
        assert_eq!(
            selection.step(choices.into_iter(), false),
            Some((ROWS - 1, B))
        );
        selection.focus = Some((ROWS - 1, B));
        assert_eq!(selection.step(choices.into_iter(), true), Some((3, A)));
        selection.focus = Some((3, A));
        assert_eq!(
            selection.step(choices.into_iter(), false),
            Some((ROWS - 1, B))
        );
        assert_eq!(selection.step(std::iter::empty(), true), None);
    }

    #[test]
    fn journal_confirmation_never_fires_through_navigation_or_overrides_a_click() {
        use bevy::ecs::system::RunSystemOnce;

        let mut world = World::new();
        let mut desk = Desk::new(Mode::Solo);
        desk.journal = Some(1);
        world.insert_resource(desk);
        let mut game = Game::lobby();
        game.phase = Phase::Playing;
        world.insert_resource(game);
        world.init_resource::<ButtonInput<MouseButton>>();
        world.init_resource::<Messages<UiSound>>();
        world.spawn((
            PrimaryWindow,
            Window {
                focused: true,
                ..default()
            },
        ));
        let title = world
            .spawn((
                Heading(Some(1)),
                Selection {
                    focus: Some((0, A)),
                    ..default()
                },
            ))
            .id();
        for (index, intent) in [Some(A), None, Some(B)].into_iter().enumerate() {
            world.spawn((Row { index, intent }, Hovered::default()));
        }
        let keys = world.spawn(ActionState::<Key>::default()).id();
        let confirm = |world: &mut World, other: Option<Key>| {
            let mut state = ActionState::default();
            state.press(&Key::Confirm);
            if let Some(key) = other {
                state.press(&key);
            }
            world.entity_mut(keys).insert(state);
            world.run_system_once(input).unwrap();
            world.resource_mut::<Desk>().click.take()
        };
        assert!(confirm(&mut world, Some(Key::MenuDown)).is_none());
        assert!(confirm(&mut world, None) == Some(Menu::Issue(B)));
        assert!(confirm(&mut world, Some(Key::Previous)).is_none());
        world.resource_mut::<Desk>().click = Some(Menu::Issue(A));
        assert!(confirm(&mut world, None) == Some(Menu::Issue(A)));
        world.entity_mut(title).despawn();
        assert!(confirm(&mut world, None).is_none());
    }

    #[test]
    fn tuning_keeps_the_selected_direction_but_uses_the_fresh_frequency() {
        use winter_sim::quest::Command::Tune;
        let tune = |up, from| Command::Quest(Tune { up, from });
        let selection = Selection {
            focus: Some((0, tune(true, 2))),
            ..default()
        };
        let rows = [false, true].map(|up| Entry {
            intent: Some(tune(up, 3)),
            ..default()
        });
        assert_eq!(selection.reconcile(&rows, false), Some((1, tune(true, 3))));
        assert_eq!(selection.reconcile(&rows[..1], false), None);
    }

    #[test]
    fn journal_follows_the_visible_intent_not_a_reused_row() {
        let mut entries = [Entry::default(), Entry::default(), Entry::default()];
        entries[1].intent = Some(A);
        entries[2].intent = Some(B);
        let mut selection = Selection::default();
        selection.focus = selection.reconcile(&entries, true);
        assert_eq!(selection.focus, Some((1, A)));
        entries.swap(1, 2);
        assert_eq!(selection.reconcile(&entries, false), Some((2, A)));
        assert_eq!(selection.reconcile(&entries, true), Some((1, B)));
        assert_eq!(selection.reconcile(&entries[..2], false), None);
        entries[2].intent = None;
        assert_eq!(selection.reconcile(&entries, false), None);
        assert_eq!(selection.reconcile(&[], true), None);
    }
}

pub(super) fn messages(
    game: Res<Game>,
    desk: Res<Desk>,
    voice: Res<crate::voice::Voice>,
    mut labels: Query<(&Alert, &mut Text, &ChildOf, &mut TextFont)>,
    mut panels: Query<&mut Node, With<AlertRow>>,
    mut dials: Query<(&AlertDial, &mut Visibility, &mut BorderGradient)>,
    mut scratch: Local<String>,
) {
    if game.phase != Phase::Playing || desk.overlay_open() {
        return;
    }
    let active = game.active(desk.me);
    let down = game.players[desk.me].rescue > 0.;
    let mut clocks = [None; 2];
    for (&Alert(slot), mut text, parent, mut font) in &mut labels {
        let mut node = panels.get_mut(parent.parent()).unwrap();
        scratch.clear();
        let mut left = None;
        match slot {
            0 => scratch.push_str(voice.status()),
            1 if !down => left = evac::alert(&mut scratch, &game, desk.me),
            2 if active && winter_sim::fronts::tracked(&game, desk.me).is_none() => {
                fronts::status(&mut scratch, &game, desk.me);
                if !scratch.is_empty() {
                    left = winter_sim::fronts::time_left(&game);
                }
            }
            3.. if active => {
                let tab = [3, 8, TEAM, TASKS, 0, 5][slot - 3];
                (section(tab).status)(&mut scratch, &game, desk.me);
            }
            _ => {}
        }
        if matches!(slot, 1 | 2) {
            clocks[slot - 1] = left;
            let inset = px(if left.is_some() { 35. } else { 13. });
            if node.padding.left != inset {
                node.padding.left = inset;
            }
        }
        let display = if scratch.is_empty() {
            Display::None
        } else {
            Display::Flex
        };
        if node.display != display {
            node.display = display;
        }
        if text.0 != *scratch {
            let size = TextFont::from_font_size(text_size(&scratch, 418., 15.)).font_size;
            if font.font_size != size {
                font.font_size = size;
            }
            text.0.clone_from(&scratch);
        }
    }
    for (&AlertDial(slot), mut visible, gradient) in &mut dials {
        if let Some(left) = clocks[slot - 1] {
            let tint = if left < 0.2 {
                RED
            } else if slot == 1 {
                AMBER
            } else {
                BLUE
            };
            activity::fill(gradient, left, tint);
            visible.set_if_neq(Visibility::Inherited);
        } else {
            visible.set_if_neq(Visibility::Hidden);
        }
    }
}
