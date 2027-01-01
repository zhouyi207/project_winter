use crate::{
    game::*,
    island, obstacles,
    scout::{self, Assignment, Order, Repair},
    sim::Input,
    trails::{Goal, Trails},
};
use bevy::prelude::Vec2;

fn drive(dir: Vec2, sprint: bool) -> Input {
    Input {
        axis: [(dir.x * 100.).round() as i8, (dir.y * 100.).round() as i8],
        sprint,
        ..Input::default()
    }
}

impl Game {
    pub(super) fn wants_drop(&self, i: usize, kind: Supply) -> bool {
        let p = &self.players[i];
        if let Some(a) = self.scout.assignment(i) {
            return match a.order {
                Order::Wood => !a.returning && kind == Supply::Wood,
                Order::Search => !a.returning && kind == Supply::Cell,
                Order::Repair => match scout::repair(self, a.owner) {
                    Repair::Build(site) => self
                        .remaining(site)
                        .any(|(needed, count)| kind == needed && p.count(kind) < count),
                    Repair::Relays => kind == Supply::Cell && !p.has(kind),
                    _ => false,
                },
                Order::Rescue => kind.edible() && p.food_slot().is_none(),
                _ => false,
            };
        }
        !p.has(kind) && (kind == Supply::Cell || kind.edible() && p.needs_meal())
    }

    pub(super) fn autopilot(&self, i: usize, trails: &Trails) -> Input {
        let p = &self.players[i];
        if !self.active(i) || p.interacted {
            return Input::default();
        }
        let task = self.scout.assignment(i);
        if !self.is_spy(i)
            && let Some(route) = crate::evac::destination(self, i)
        {
            let goal = match route {
                Route::Car => Goal::Car,
                Route::Boat => Goal::Project(Site::Boat),
                Route::Plane => Goal::Project(Site::Plane),
            };
            let mut input = self.work(i, trails, goal);
            input.sprint = true;
            return input;
        }
        if let Some(input) = self.assist_nearby(i) {
            return input;
        }
        if let Some(input) = crate::explore::assist(self, i, trails) {
            return input;
        }
        // A repair assignment gives an infiltrator access, not a change of
        // allegiance. Post a lookout to deter them; arriving mid-act leaves
        // a witness. Other explicit orders and emergency aid take precedence.
        if self.is_spy(i)
            && task.is_none_or(|a| a.order == Order::Repair)
            && p.heat >= 20.
            && let Some(breach) = self.sabotage(i)
            && (matches!(breach, Action::Tamper(Site::Boat | Site::Plane))
                || task.is_some() && self.built(Site::Radio) && matches!(breach, Action::Cut(_)))
            && (p.action == Some(breach)
                || p.action.is_none()
                    && !(0..SEATS).any(|j| j != i && self.active(j) && self.visible_to(i, j)))
        {
            return Input {
                sabotage: true,
                ..Input::default()
            };
        }
        let mut input = Input::default();
        let rescue = task.is_some_and(|a| a.order == Order::Rescue)
            && self.players.iter().any(|other| other.rescue > 0.);
        if p.needs_meal() && !rescue {
            input.item = p.ration();
        }
        if p.stance == Stance::Warming && p.heat < 76. && !rescue {
            return input;
        }
        if self.nearest_drop(i).is_some() {
            input.interact = true;
            return input;
        }
        let mut next = if let Some(a) = task {
            if p.heat < 16. && p.food_slot().is_none() && !rescue {
                self.work(i, trails, Goal::Home(i))
            } else {
                self.ordered_input(i, trails, a)
            }
        } else {
            self.work(i, trails, self.destination(i))
        };
        next.item = next.item.or(input.item);
        next
    }

    fn travel(&self, i: usize, trails: &Trails, goal: Goal) -> Option<Input> {
        let dir = trails.heading(self.players[i].pos, goal);
        (dir != Vec2::ZERO).then(|| {
            drive(
                dir,
                self.storm() || self.ready() || self.animals.iter().any(|a| a.target() == Some(i)),
            )
        })
    }

    fn work(&self, i: usize, trails: &Trails, goal: Goal) -> Input {
        if let Some(input) = self.travel(i, trails, goal) {
            return input;
        }
        let p = &self.players[i];
        let mut input = Input::default();
        match goal {
            Goal::Tower(t) if self.is_spy(i) && self.powered(t) && !self.scout.ordered(i) => {
                input.sabotage = true
            }
            Goal::Tower(_) | Goal::Box(_) => input.activate = true,
            Goal::Car | Goal::Project(_) => {
                input.activate = match self.field_prompt(i) {
                    Some(Interaction::Work(
                        Action::Deliver(..) | Action::Depart(_) | Action::Patch(_),
                    )) => true,
                    Some(Interaction::Work(Action::Transmit)) => !self.human_crew(),
                    _ => false,
                };
            }
            Goal::Home(_) => input.interact = p.heat < 76. && p.stance != Stance::Warming,
        }
        input
    }

    fn human_crew(&self) -> bool {
        (0..SEATS).any(|i| self.humans[i] && !self.is_spy(i) && self.active(i))
    }

    fn supply_box(&self, i: usize, delivery: Option<Goal>) -> Option<usize> {
        let p = &self.players[i];
        let mut occupied = 0u32;
        for (j, other) in self.players.iter().enumerate() {
            if j != i
                && let Some(Action::Loot(b)) = other.action
            {
                occupied |= 1 << b;
            }
        }
        if let Some(Action::Loot(b)) = p.action
            && self.loot[b].sealed()
            && occupied & (1 << b) == 0
        {
            return Some(b);
        }
        let boxes = &island::map().boxes;
        let to = delivery.map(Goal::position);
        (0..BOX_COUNT)
            .filter(|&b| self.loot[b].sealed() && occupied & (1 << b) == 0)
            .min_by_key(|&b| match to {
                Some(to) => ((p.pos.distance(boxes[b]) + boxes[b].distance(to)) * 10.) as u32,
                None => boxes[b].distance_squared(p.pos) as u32,
            })
    }

    fn search(&self, i: usize, trails: &Trails) -> Input {
        if self.players[i].space() == 0 {
            return self.make_space(i);
        }
        let goal = self.supply_box(i, None).map_or(Goal::Home(i), Goal::Box);
        self.work(i, trails, goal)
    }

    fn make_space(&self, i: usize) -> Input {
        let p = &self.players[i];
        let food = p.food_slot();
        let slot = (0..EQUIPPED)
            .filter(|&n| Some(n) != food)
            .min_by_key(|&n| p.slot(n).is_some_and(|kind| self.wants_drop(i, kind)));
        Input {
            item: slot.and_then(|n| p.slot(n).map(|kind| ItemCommand::Drop(n, kind))),
            ..Input::default()
        }
    }

    pub(super) fn rush_to_patient(&self, i: usize, trails: &Trails, target: Vec2) -> Input {
        let p = &self.players[i];
        if p.interacted {
            return Input::default();
        }
        if matches!(p.stance, Stance::Warming | Stance::Sleeping) {
            return Input {
                interact: true,
                ..Input::default()
            };
        }
        if matches!(
            self.rescue_prompt(i),
            Some(Interaction::Work(Action::Rescue(_)))
        ) {
            return Input {
                activate: true,
                ..Input::default()
            };
        }
        drive(trails.toward(i, p.pos, target, 1.3), true)
    }

    fn ordered_input(&self, i: usize, trails: &Trails, a: Assignment) -> Input {
        let p = &self.players[i];
        let owner = self.players[a.owner].pos;
        let approach =
            |goal: Vec2, reach, sprint| drive(trails.toward(i, p.pos, goal, reach), sprint);
        match a.order {
            Order::Auto => self.work(i, trails, self.destination(i)),
            Order::Home => self.work(i, trails, Goal::Home(i)),
            Order::Wait => approach(a.anchor, 0.45, false),
            Order::Follow => approach(owner, 1.9, p.pos.distance_squared(owner) > 20.),
            Order::Guard => {
                if let Some(animal) = self
                    .animals
                    .iter()
                    .filter(|a| {
                        a.hp > 0
                            && a.target().is_some()
                            && (a.pos.distance_squared(owner) <= 7. * 7. || a.target() == Some(i))
                    })
                    .min_by(|a, b| {
                        a.pos
                            .distance_squared(p.pos)
                            .total_cmp(&b.pos.distance_squared(p.pos))
                    })
                {
                    if p.pos.distance(animal.pos) < animal.kind.radius() + 0.96
                        && obstacles::reachable(p.pos, animal.pos)
                    {
                        return self.strike_at(i, animal.pos);
                    }
                    return approach(animal.pos, animal.kind.radius() + 0.8, true);
                }
                approach(owner, 2., true)
            }
            Order::Rescue => {
                let patient = self
                    .players
                    .iter()
                    .filter(|other| other.rescue > 0.)
                    .min_by(|a, b| {
                        a.pos
                            .distance_squared(p.pos)
                            .total_cmp(&b.pos.distance_squared(p.pos))
                    });
                if let Some(patient) = patient {
                    if p.food_slot().is_none() {
                        return self.search(i, trails);
                    }
                    return self.rush_to_patient(i, trails, patient.pos);
                }
                approach(owner, 2., true)
            }
            Order::Wood | Order::Search if a.returning => {
                let mut input = approach(owner, 1.45, true);
                if input.axis == [0, 0] {
                    let kind = if a.order == Order::Wood {
                        Supply::Wood
                    } else {
                        Supply::Cell
                    };
                    input.item = (0..EQUIPPED)
                        .find(|&n| p.slot(n) == Some(kind))
                        .map(|n| ItemCommand::Drop(n, kind));
                }
                input
            }
            Order::Search => self.search(i, trails),
            Order::Wood => self.gather(i, trails, Supply::Wood, Goal::Home(i)),
            Order::Repair => self.repair(i, trails, a.owner),
        }
    }

    fn strike_at(&self, i: usize, point: Vec2) -> Input {
        let p = &self.players[i];
        if let Some(hand) = p.equipped()
            && (hand.ranged() || self.arsenal.kits[i].durability(hand) == 0)
        {
            let command = if p.space() == 0 {
                ItemCommand::Drop(EQUIPPED, hand)
            } else {
                ItemCommand::Use(EQUIPPED, hand)
            };
            return Input {
                item: Some(command),
                ..Input::default()
            };
        }
        let dir = (point - p.pos).normalize_or_zero();
        let mut input = drive(dir, false);
        // Don't swing through another survivor, even while cutting timber.
        input.attack = !self.players.iter().enumerate().any(|(j, other)| {
            let delta = other.pos - p.pos;
            i != j
                && self.active(j)
                && delta.length_squared() <= 1.75 * 1.75
                && dir.dot(delta) >= 0.60 * delta.length()
        });
        if !input.attack {
            input.axis = [0, 0];
            input.guard = true;
        }
        input
    }

    fn gather(&self, i: usize, trails: &Trails, kind: Supply, fallback: Goal) -> Input {
        let p = &self.players[i];
        if !p.can_fit(kind, 2) {
            return self.make_space(i);
        }
        let Some((stand, target)) = trails.harvest(self, i, kind) else {
            return self.work(i, trails, fallback);
        };
        if p.pos.distance_squared(stand) < 0.06 * 0.06 {
            return self.strike_at(i, target);
        }
        drive(trails.toward(i, p.pos, stand, 0.05), false)
    }

    fn repair_load(&self, i: usize, owner: usize, site: Site) -> Option<(Supply, u16)> {
        if let Some(load) = self
            .remaining(site)
            .find(|&(kind, _)| self.players[i].has(kind))
        {
            return Some(load);
        }
        // Assign one stack per gatherer, one trip per non-stackable cell.
        // Two bots swinging from the same stand would block each other.
        let rank = (0..i)
            .filter(|&j| self.scout.order(owner, j) == Some(Order::Repair))
            .count();
        self.remaining(site)
            .flat_map(|load @ (kind, count)| {
                std::iter::repeat_n(
                    load,
                    if kind.stackable() {
                        1
                    } else {
                        usize::from(count)
                    },
                )
            })
            .nth(rank)
    }

    fn repair(&self, i: usize, trails: &Trails, owner: usize) -> Input {
        let p = &self.players[i];
        let home = || self.work(i, trails, Goal::Home(i));
        let stage = scout::repair(self, owner);
        let (mut goal, need_cell) = match stage {
            Repair::Standby(_) => return home(),
            Repair::Patch(_) if self.is_spy(i) && self.cooldown > 0. => return home(),
            Repair::Patch(site) | Repair::Seal(site) => (Goal::Project(site), false),
            Repair::Relays => {
                // Finish partly powered towers first. Don't race another
                // installer for the last socket if a second tower needs work.
                let tower = scout::available_relays(self)
                    .min_by_key(|&t| {
                        let busy = self.power[t] + 1 == CAPACITY
                            && self.players.iter().enumerate().any(|(j, other)| {
                                j != i && other.action == Some(Action::Install(t))
                            });
                        (
                            busy,
                            CAPACITY - self.power[t],
                            Goal::Tower(t).position().distance_squared(p.pos) as u32,
                        )
                    })
                    .unwrap();
                (Goal::Tower(tower), !p.has(Supply::Cell))
            }
            Repair::Build(site) => {
                let project = Goal::Project(site);
                let Some((kind, count)) = self.repair_load(i, owner, site) else {
                    return home();
                };
                let carried = p.count(kind);
                // Gather a full stack before the long haul to the quay. An
                // on-site worker can always contribute a partial delivery.
                if kind != Supply::Cell
                    && carried < count
                    && (carried == 0 || !crate::quest::at_site(self, i, site))
                {
                    let fallback = if carried > 0 { project } else { Goal::Home(i) };
                    return self.gather(i, trails, kind, fallback);
                }
                (project, kind == Supply::Cell && carried == 0)
            }
        };
        if need_cell {
            let Some(b) = self.supply_box(i, Some(goal)) else {
                return home();
            };
            if p.space() == 0 {
                return self.make_space(i);
            }
            goal = Goal::Box(b);
        }
        if let Some(input) = self.travel(i, trails, goal) {
            return input;
        }
        // Holding interact must never start a nearby puzzle or transmit on
        // behalf of a player. Let normal interaction resolve and pay the cost.
        let activate = match (goal, self.field_prompt(i)) {
            (Goal::Box(b), Some(Interaction::Work(Action::Loot(id)))) => id == b,
            (Goal::Tower(t), Some(Interaction::Work(Action::Install(id)))) => id == t,
            (
                Goal::Project(site),
                Some(Interaction::Work(Action::Deliver(s, _) | Action::Patch(s))),
            ) => site == s,
            (
                Goal::Project(_),
                Some(Interaction::Work(Action::Fronts(crate::fronts::Task::Seal))),
            ) => matches!(stage, Repair::Seal(_)),
            _ => false,
        };
        Input {
            activate,
            ..Input::default()
        }
    }

    fn destination(&self, i: usize) -> Goal {
        let p = &self.players[i];
        if p.heat < 20. && p.food_slot().is_none() {
            return Goal::Home(i);
        }
        let crew = !self.is_spy(i);
        // Finish work already in progress before choosing the next route.
        if let Some(task) = p.action {
            match task {
                Action::Loot(b) => return Goal::Box(b),
                Action::Install(t) | Action::Cut(t) => return Goal::Tower(t),
                Action::Deliver(site, _) | Action::Tamper(site) | Action::Patch(site) => {
                    return Goal::Project(site);
                }
                Action::Transmit => return Goal::Project(Site::Radio),
                Action::Depart(_)
                | Action::Rescue(_)
                | Action::BreakIce(_)
                | Action::Explore(_)
                | Action::Quest(_)
                | Action::Arsenal(_)
                | Action::Fronts(_)
                | Action::Workshop(_) => {}
            }
        }
        let map = island::map();
        let nearest = |idx: &usize| map.towers[*idx].distance_squared(p.pos) as u32;
        if !crew && self.cooldown < 7. {
            // When there is no live distress call, patrol completed escape
            // sites instead of repeatedly cutting unrelated towers.
            if (!self.built(Site::Radio) || self.online() < 2)
                && let Some(site) = [Site::Boat, Site::Plane]
                    .into_iter()
                    .filter(|&site| self.built(site))
                    .min_by_key(|site| site.position().distance_squared(p.pos).to_bits())
            {
                return Goal::Project(site);
            }
            if let Some(t) = (0..3).filter(|&t| self.powered(t)).min_by_key(nearest) {
                return Goal::Tower(t);
            }
        }
        if crew
            && self.built(Site::Generator)
            && self.online() >= 2
            && !self.built(Site::Radio)
            && !self.human_crew()
        {
            return Goal::Project(Site::Radio);
        }
        let relay = (0..3)
            .filter(|&t| self.power[t] < CAPACITY && self.lock[t] == 0.)
            .min_by_key(|&t| (t != (i + 2) % 3, nearest(&t)));
        // Assign one mechanic to the generator; others can repair relays in
        // parallel. A partly repaired ship/plane is a request for spare cells.
        let mechanic = (0..SEATS).find(|&j| {
            !self.humans[j] && !self.is_spy(j) && self.active(j) && !self.scout.ordered(j)
        });
        let mut need = relay.map(Goal::Tower);
        if crew && (mechanic == Some(i) || need.is_none()) {
            for site in [Site::Boat, Site::Plane, Site::Generator] {
                if site == Site::Plane && !self.built(Site::Bridge) {
                    continue;
                }
                let started =
                    site == Site::Generator || self.remaining(site).ne(site.cost().iter().copied());
                if started && self.remaining(site).any(|(kind, _)| kind == Supply::Cell) {
                    need = Some(Goal::Project(site));
                    break;
                }
            }
        }
        if p.space() > 0
            && (!p.has(Supply::Cell) && need.is_some() || p.food_slot().is_none() && p.food < 45.)
        {
            let to = need.map_or(HEARTH, Goal::position);
            let supply = (0..BOX_COUNT)
                .filter(|&b| self.loot[b].sealed())
                .min_by_key(|&b| {
                    let taken = self
                        .players
                        .iter()
                        .any(|other| other.action == Some(Action::Loot(b)));
                    (
                        taken,
                        b < 2,
                        ((p.pos.distance(map.boxes[b]) + map.boxes[b].distance(to)) * 10.) as u32,
                    )
                });
            return supply.map_or(Goal::Home(i), Goal::Box);
        }
        need.unwrap_or(Goal::Home(i))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{cabin, explore, fronts, quest, scout::Command};
    use std::sync::LazyLock;

    static TRAILS: LazyLock<Trails> = LazyLock::new(Trails::default);

    fn mechanic(route: Route) -> Game {
        let mut g = Game::lobby();
        g.humans = [true, false, true, true];
        g.begin(None, 7397);
        g.phase = Phase::Playing;
        quest::issue(&mut g, 2, quest::Command::Track(route));
        scout::issue(&mut g, 2, Command::Give(1, Order::Repair));
        g
    }

    fn build(g: &mut Game, site: Site) {
        for &(kind, count) in site.cost() {
            for _ in 0..count {
                assert!(g.players[1].store(kind));
            }
            g.deliver(1, site, kind);
        }
    }

    #[test]
    fn changing_the_issuers_route_redirects_cargo_before_payment_and_opens_the_airstrip_in_order() {
        let mut g = mechanic(Route::Boat);
        g.players[1].pos = Site::Boat.position();
        g.players[1].store(Supply::Cell);
        g.fault[Site::Generator as usize] = 20.;
        g.step(&[Input::default(); SEATS], &TRAILS);
        assert_eq!(
            g.players[1].action,
            Some(Action::Deliver(Site::Boat, Supply::Cell))
        );
        quest::issue(&mut g, 2, quest::Command::Track(Route::Plane));
        assert!(g.wants_drop(1, Supply::Stone));
        assert!(!g.wants_drop(1, Supply::Cell));
        g.step(&[Input::default(); SEATS], &TRAILS);
        assert_eq!(g.players[1].action, None);
        assert!(g.players[1].has(Supply::Cell));
        assert!(
            g.remaining(Site::Boat)
                .eq(Site::Boat.cost().iter().copied())
        );

        g.players[1].pos = Site::Bridge.position();
        for &(kind, count) in Site::Bridge.cost() {
            assert!(g.players[1].store_stack(Stack { kind, count }));
        }
        for _ in 0..(4 * crate::clock::HZ + 4) {
            g.step(&[Input::default(); SEATS], &TRAILS);
        }
        assert!(g.built(Site::Bridge));
        assert!(!g.wants_drop(1, Supply::Stone));
        assert!(g.wants_drop(1, Supply::Cell));
        g.players[1].pos = Site::Plane.position();
        g.step(&[Input::default(); SEATS], &TRAILS);
        assert_eq!(
            g.players[1].action,
            Some(Action::Deliver(Site::Plane, Supply::Cell))
        );
    }

    #[test]
    fn boat_crew_split_the_load_and_skip_claimed_or_empty_caches() {
        let mut g = mechanic(Route::Boat);
        g.humans[3] = false;
        g.players[3].pack.fill(None);
        scout::issue(&mut g, 2, Command::Select(3));
        scout::issue(&mut g, 2, Command::Give(3, Order::Repair));
        assert_eq!(g.repair_load(1, 2, Site::Boat), Some((Supply::Wood, 6)));
        assert_eq!(g.repair_load(3, 2, Site::Boat), Some((Supply::Cell, 1)));
        assert!(!g.wants_drop(1, Supply::Stone));
        let (stand, _) = TRAILS.harvest(&g, 1, Supply::Wood).unwrap();
        g.players[1].pos = stand;
        g.players[1].store(Supply::Wood);
        assert!(g.autopilot(1, &TRAILS).attack);

        let to = Some(Goal::Project(Site::Boat));
        let b = g.supply_box(3, to).unwrap();
        g.players[3].pos = island::map().boxes[b] + Vec2::Y * 1.5;
        g.players[0].action = Some(Action::Loot(b));
        assert_ne!(g.supply_box(3, to), Some(b));
        for id in 0..BOX_COUNT {
            if id != b {
                explore::open_cache(&mut g, 0, id);
            }
        }
        assert!(!g.autopilot(3, &TRAILS).activate);
        g.players[0].action = None;
        assert!(g.autopilot(3, &TRAILS).activate);
        explore::open_cache(&mut g, 0, b);
        assert!(!g.autopilot(3, &TRAILS).activate);
    }

    #[test]
    fn two_live_relays_leave_wiring_and_transmission_to_the_player() {
        let mut g = mechanic(Route::Car);
        g.power = [CAPACITY, CAPACITY - 1, 0];
        g.players[1].pos = island::map().towers[1] + Vec2::Y * 2.;
        g.players[1].store(Supply::Cell);
        assert!(!g.autopilot(1, &TRAILS).activate);
        build(&mut g, Site::Generator);
        g.lock[1] = 8.;
        assert!(!g.autopilot(1, &TRAILS).activate);
        g.lock[2] = 8.;
        assert!(matches!(scout::repair(&g, 2), Repair::Standby(_)));
        g.lock[1] = 0.;
        for _ in 0..(2 * crate::clock::HZ) {
            g.step(&[Input::default(); SEATS], &TRAILS);
        }
        assert_eq!(g.online(), 2);
        assert!(!g.wants_drop(1, Supply::Cell));
        assert!(!g.quest.wired());
        g.players[1].pos = Site::Generator.position();
        assert!(g.autopilot(1, &TRAILS).command.is_none());
        quest::complete(&mut g, Route::Car);
        g.players[1].pos = Site::Radio.position();
        assert!(!g.autopilot(1, &TRAILS).activate);
        g.transmit();
        g.fault[Site::Radio as usize] = 15.;
        g.step(&[Input::default(); SEATS], &TRAILS);
        assert_eq!(g.players[1].action, Some(Action::Patch(Site::Radio)));
    }

    #[test]
    fn a_finished_boat_still_gets_emergency_repairs_but_not_automatic_quest_work() {
        let mut g = mechanic(Route::Boat);
        build(&mut g, Site::Boat);
        g.players[1].pos = Site::Boat.position();
        g.players[1].store(Supply::Fuel);
        g.players[1].store(Supply::Wood);
        assert!(matches!(scout::repair(&g, 2), Repair::Standby(_)));
        assert!(!g.autopilot(1, &TRAILS).activate);
        g.fronts.event = Some(fronts::Event::Leak(Route::Boat));
        g.fronts.origin = Site::Boat.position();
        assert!(g.autopilot(1, &TRAILS).activate);
        g.players[0].pos = g.players[1].pos + Vec2::X;
        g.players[0].fall();
        g.step(&[Input::default(); SEATS], &TRAILS);
        assert_eq!(g.players[1].action, Some(Action::Rescue(0)));
        g.fronts.event = None;
        quest::complete(&mut g, Route::Boat);
        quest::issue(&mut g, 2, quest::Command::Track(Route::Plane));
        assert!(g.autopilot(1, &TRAILS).sprint);
    }

    #[test]
    fn a_lookout_deters_covert_sabotage_and_a_late_witness_can_report_it() {
        let mut g = mechanic(Route::Boat);
        g.spy = Some(1);
        g.cooldown = 0.;
        for animal in &mut g.animals {
            animal.hp = 0;
        }
        build(&mut g, Site::Boat);
        let pier = Site::Boat.position();
        g.players[1].pos = pier;
        g.players[2].pos = pier + Vec2::X;
        assert!(matches!(g.destination(1), Goal::Project(Site::Boat)));
        assert!(!g.autopilot(1, &TRAILS).sabotage);
        g.players[2].pos = BASE;
        g.step(&[Input::default(); SEATS], &TRAILS);
        assert_eq!(g.players[1].action, Some(Action::Tamper(Site::Boat)));
        g.players[2].pos = pier + Vec2::X;
        for _ in 0..4 * crate::clock::HZ {
            g.step(&[Input::default(); SEATS], &TRAILS);
        }
        assert!(g.fault[Site::Boat as usize] > 0.);
        assert_eq!(g.evac.records[1].breaches, 1);
        assert!(g.social.seen[2][1].is_some());
        assert_eq!(g.scout.order(2, 1), Some(Order::Repair));
        assert_ne!(g.players[1].action, Some(Action::Patch(Site::Boat)));
    }

    #[test]
    fn an_ordered_responder_uses_the_door_instead_of_pushing_into_a_wall() {
        let trails = &*TRAILS;
        let mut g = Game::lobby();
        g.phase = Phase::Playing;
        scout::setup(&mut g, 7397);
        g.players[1].pos = HEARTH;
        g.players[2].pos = cabin::REST[0];
        g.players[2].fall();
        scout::issue(&mut g, 0, Command::Give(1, Order::Rescue));
        let mut crossed_steps = false;
        for _ in 0..150 {
            let input = g.autopilot(1, trails);
            let p = &mut g.players[1];
            crossed_steps |= cabin::on_steps(p.pos);
            if input.activate {
                break;
            }
            let dir = Vec2::new(input.axis[0] as f32, input.axis[1] as f32).normalize_or_zero();
            p.pos += dir * 3.2 * TICK;
            assert!(obstacles::free_at(p.pos, obstacles::RADIUS));
        }
        assert!(crossed_steps);
        assert_eq!(
            g.rescue_prompt(1),
            Some(Interaction::Work(Action::Rescue(2)))
        );
        assert!(g.autopilot(1, trails).activate);
    }
}
