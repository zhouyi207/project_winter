use super::*;
use winter_sim::{combat::IMPACT, explore, fishing::Spot, fronts, quest, workshop};

// Resolve by GLB name, never by an exporter's clip order. A graph and its
// authored durations are shared by all players wearing the same suit.
macro_rules! clips {
    ($($clip:ident),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(super) enum Clip { $($clip),+ }
        const NAMES: &[&str] = &[$(stringify!($clip)),+];
    };
}
clips!(
    Idle, Walk, Run, Repair, Signal, Chop, Sit, Warm, Sleep, Punch, Bash, Slash, Thrust, Dig, Mine,
    Search, Gather, Rescue, Lever, Radio, Pour, Lift, Carry, Haul, Fish, Reel, Down, Flinch, Eat,
    Treat, Place, Limp, Cold, Winded, Caught, Board,
);
use Clip::*;

pub(super) struct Bank {
    pub(super) graph: AnimationGraphHandle,
    nodes: Vec<AnimationNodeIndex>,
    lengths: [f32; NAMES.len()],
}

impl Bank {
    pub(super) fn new(
        suit: &Gltf,
        clips: &Assets<AnimationClip>,
        graphs: &mut Assets<AnimationGraph>,
    ) -> Self {
        let handles = NAMES
            .iter()
            .map(|&name| suit.named_animations[name].clone());
        let lengths = std::array::from_fn(|n| {
            clips
                .get(&suit.named_animations[NAMES[n]])
                .unwrap()
                .duration()
        });
        let (graph, nodes) = AnimationGraph::from_clips(handles);
        Self {
            graph: AnimationGraphHandle(graphs.add(graph)),
            nodes,
            lengths,
        }
    }
}

impl Clip {
    // Metres in the contact trajectories in art/motion.py, not nominal player speeds.
    fn stride(self) -> Option<f32> {
        Some(match self {
            Walk => 1.78,
            Run => 2.80,
            Haul => 1.40,
            Limp => 1.30,
            _ => return None,
        })
    }

    fn fade(self, from: Self) -> f32 {
        match (self, from) {
            (Down, _) | (Flinch, _) => 0.057,
            (Sleep, _) | (_, Sleep) => 0.56,
            (_, Down) => 0.48,
            (_, Sit) => 0.35,
            (Punch | Bash | Chop | Thrust | Mine | Dig | Slash, _) => 0.105,
            (Reel, Fish) => 0.08,
            (a, b) if a.stride().is_some() && b.stride().is_some() => 0.18,
            _ => 0.155,
        }
    }
}

fn strike(kind: Option<Supply>) -> Clip {
    match kind {
        Some(Supply::Axe) => Chop,
        Some(Supply::Pickaxe) => Mine,
        Some(Supply::Shovel) => Dig,
        Some(Supply::Knife) => Slash,
        Some(Supply::Spear) => Thrust,
        Some(Supply::Stick) => Bash,
        _ => Punch,
    }
}

pub(in crate::world) fn work_tool(action: Action, equipped: Option<Supply>) -> bool {
    use Supply::*;
    match action {
        Action::BreakIce(_) => matches!(equipped, Some(Shovel | Pickaxe)),
        Action::Quest(quest::Task::Dig) | Action::Fronts(fronts::Task::Dig) => {
            equipped == Some(Shovel)
        }
        Action::Workshop(workshop::Task::Chop(_)) => equipped == Some(Axe),
        Action::Workshop(workshop::Task::Mine(_)) => equipped == Some(Pickaxe),
        Action::Workshop(workshop::Task::Gather(n)) => matches!(
            (equipped, workshop::nodes()[n as usize].kind),
            (Some(Pickaxe), Ore | Stone) | (Some(Axe), Wood) | (Some(Knife), Leather | Cloth)
        ),
        _ => false,
    }
}

// Number of complete motions in a timed job. Tasks with the same visible
// meaning stay indistinguishable to the crew, including redacted sabotage.
fn work(action: Action, tool: Option<Supply>) -> (Clip, f32) {
    use Action::*;
    match action {
        BreakIce(_) => (strike(tool), 2.),
        Action::Rescue(_) | Fronts(fronts::Task::Rewarm) => (Clip::Rescue, 1.),
        Loot(_)
        | Explore(explore::Task::Search(_) | explore::Task::Take(..) | explore::Task::Supply(..))
        | Fronts(fronts::Task::Open | fronts::Task::Take(_)) => (Search, 1.),
        Explore(explore::Task::Lever(_)) | Fronts(fronts::Task::Seal) => (Lever, 1.),
        Explore(explore::Task::Override(_)) => (Lever, 3.),
        Deliver(_, Supply::Fuel) => (Pour, 1.),
        Install(_) | Cut(_) | Patch(_) | Tamper(_) | Deliver(..) => (Repair, 1.),
        Transmit => (Radio, 1.),
        Depart(_) => (Board, 2.),
        Quest(quest::Task::Dig) | Fronts(fronts::Task::Dig) => (Dig, 3.),
        Quest(quest::Task::Lift | quest::Task::Fit) | Fronts(fronts::Task::FreeSled) => (Lift, 0.5),
        Quest(quest::Task::Fuel) => (Pour, 1.),
        Quest(quest::Task::Light) => (Place, 1.),
        Quest(quest::Task::Panel(_)) => (Repair, 2.),
        Arsenal(winter_sim::arsenal::Task::Release(_)) => (Clip::Rescue, 1.),
        Arsenal(winter_sim::arsenal::Task::Disarm(..)) => (Place, 1.),
        Workshop(_) if work_tool(action, tool) => (strike(tool), 1.),
        Workshop(_) => (Gather, 1.),
    }
}

#[derive(Clone, Copy)]
struct Request {
    clip: Clip,
    phase: Option<f32>,
}

impl Request {
    fn timed(clip: Clip, t: f32) -> Self {
        Self {
            clip,
            phase: Some(t.clamp(0., 1.)),
        }
    }

    fn select(game: &Game, i: usize, old: Option<Clip>, lag: f32, gestures: &Gestures) -> Self {
        let p = &game.players[i];
        let kit = &game.arsenal.kits[i];
        let c = &kit.conditions;
        let clip = if p.hp <= 0. {
            Down
        } else if let Some(action) = p.action {
            let (clip, cycles) = work(action, p.equipped());
            let progress = (p.progress - lag / action.seconds()).max(0.);
            // Lift reaches the first Carry pose at the midpoint. Fitting
            // reverses the lift up to the point the hands release the load.
            let t = if action == Action::Quest(quest::Task::Fit) {
                0.5 + 0.29 * progress
            } else if let Action::Workshop(
                task @ (workshop::Task::Chop(_) | workshop::Task::Mine(_)),
            ) = action
            {
                // Assisted work pays on the last tick, unlike a free swing.
                // Reach the authored contact pose then, not 0.3 s too early.
                let contact = f32::from(IMPACT) / f32::from(SWING_TICKS);
                let repeating = game.workshop.strikes[i].is_some_and(|hit| {
                    hit.task == task
                        && ((game.elapsed_ticks() - hit.tick) as f32 * TICK
                            - p.progress * action.seconds())
                        .abs()
                            < TICK * 0.5
                });
                if repeating {
                    (contact + progress).fract()
                } else {
                    contact * progress
                }
            } else {
                (progress * cycles).fract()
            };
            return Self::timed(clip, t);
        } else {
            match p.stance {
                Stance::Attacking => {
                    let swing = f32::from(p.swing) + 1. - lag / TICK;
                    return Self::timed(strike(p.equipped()), swing / f32::from(SWING_TICKS));
                }
                Stance::Sleeping => Sleep,
                Stance::Warming => Warm,
                Stance::Sitting => Sit,
                Stance::Fishing { pond, .. } => {
                    if game.fishing_spot(pond) == Spot::Bite {
                        Reel
                    } else {
                        Fish
                    }
                }
                Stance::Standing => {
                    if let Some((clip, phase)) = gestures.active(i) {
                        return Self::timed(clip, phase);
                    }
                    if let Some(hit) = game.workshop.strikes[i]
                        && hit.landing.is_some()
                        && p.speed < 0.06
                        && work_tool(Action::Workshop(hit.task), p.equipped())
                    {
                        let age = (game.elapsed_ticks() - hit.tick + 1) as f32 * TICK - lag;
                        if age < 0.26 {
                            return Self::timed(
                                strike(p.equipped()),
                                f32::from(IMPACT) / f32::from(SWING_TICKS) + age * 1.5,
                            );
                        }
                    }
                    let moving = p.speed
                        > if old.is_some_and(|c| c.stride().is_some()) {
                            0.06
                        } else {
                            0.18
                        };
                    if game.quest.carrying(i) {
                        if moving { Haul } else { Carry }
                    } else if c.caught != 0 {
                        Caught
                    } else if moving {
                        if c.fracture != 0 {
                            Limp
                        } else if p.speed > if old == Some(Run) { 3.68 } else { 4.12 } {
                            Run
                        } else {
                            Walk
                        }
                    } else if kit.guarding
                        || kit.drawing.is_some()
                        || p.equipped().is_some_and(Supply::ranged)
                    {
                        Idle
                    } else if p.heat < 18. || c.frostbite != 0 {
                        Cold
                    } else if p.exhausted || c.fatigue != 0 {
                        Winded
                    } else {
                        Idle
                    }
                }
            }
        };
        Self { clip, phase: None }
    }
}

#[derive(Component)]
pub(super) struct Motion {
    seat: usize,
    suit: usize,
    playing: Option<Clip>,
    position: Option<Vec2>,
    clock: f32,
    gait: f32,
    fade: f32,
    span: f32,
}

impl Motion {
    pub(super) fn new(seat: usize, suit: usize) -> Self {
        Self {
            seat,
            suit,
            playing: None,
            position: None,
            clock: 0.,
            gait: 0.25,
            fade: 1.,
            span: 0.,
        }
    }

    fn step(&mut self, metres: f32, stride: f32) -> Option<f32> {
        // A room cut is not a stride. Keep phase across a walk/run or injured transition.
        if metres > 1.25 {
            return None;
        }
        let phase = self.gait + metres / stride;
        let planted = if phase >= 1. {
            Some(1.)
        } else if self.gait < 0.5 && phase >= 0.5 {
            Some(-1.)
        } else {
            None
        };
        self.gait = phase.fract();
        planted
    }

    fn play(&mut self, player: &mut AnimationPlayer, bank: &Bank, request: Request, dt: f32) {
        let Request { clip, phase } = request;
        let node = bank.nodes[clip as usize];
        let length = bank.lengths[clip as usize];
        if self.playing != Some(clip) {
            if let Some(old) = self.playing {
                self.span = clip.fade(old);
                self.fade = 0.;
            }
            self.clock = if clip == Idle {
                self.seat as f32 * 0.83
            } else {
                0.
            };
            self.playing = Some(clip);
        }
        self.clock = if let Some(t) = phase {
            length * t
        } else if clip.stride().is_some() {
            length * self.gait
        } else {
            let next = self.clock + dt;
            // First play the descent, then repeat only the held breath, never stand up mid-rest.
            if matches!(clip, Sit | Down) && next >= length - 0.8 {
                next - (length - 1.6)
            } else {
                next % length
            }
        };
        let mut weight = 1.;
        if self.fade < 1. {
            let before = smooth(1. - self.fade);
            self.fade = (self.fade + dt / self.span).min(1.);
            if self.fade == 1. {
                player.stop_all();
            } else {
                // Fade the *displayed mix*, not just the previous destination. A rapid
                // reversal retains all contributing weights and cannot restart a foot.
                let tail = smooth(1. - self.fade) / before;
                for (&id, active) in player.playing_animations_mut() {
                    if id != node {
                        let w = active.weight() * tail;
                        active.set_weight(w);
                        weight -= w;
                    }
                }
                for posture in [Sit, Down] {
                    if let Some(active) = player.animation_mut(bank.nodes[posture as usize]) {
                        let end = bank.lengths[posture as usize];
                        // Mirror an interrupted descent instead of racing to the floor first.
                        let remaining = active.seek_time().min(0.8).min(end - active.seek_time());
                        active.set_seek_time(end - (remaining - dt * 0.8 / self.span).max(0.));
                    }
                }
                if clip.stride().is_some() {
                    for other in [Walk, Run, Limp, Haul] {
                        if let Some(active) = player.animation_mut(bank.nodes[other as usize]) {
                            active.set_seek_time(bank.lengths[other as usize] * self.gait);
                        }
                    }
                }
            }
        }
        player
            .play(node)
            .pause()
            .set_seek_time(self.clock)
            .set_weight(weight.max(0.));
    }
}

pub(super) fn animate(
    game: Res<Game>,
    desk: Res<Desk>,
    frame: Res<Frame>,
    time: Res<Time>,
    wardrobe: Res<Wardrobe>,
    gestures: Res<Gestures>,
    mut steps: ResMut<Footfalls>,
    mut players: Query<(&mut AnimationPlayer, &mut Motion)>,
) {
    steps.0.fill(None);
    let frozen = desk.frozen();
    for (mut player, mut motion) in &mut players {
        if frozen && motion.playing.is_some() {
            continue;
        }
        let i = motion.seat;
        let request = Request::select(&game, i, motion.playing, frame.lag, &gestures);
        let pos = frame.pos[i];
        if let Some(last) = motion.position.replace(pos)
            && let Some(stride) = request.clip.stride()
            && let Some(side) = motion.step(pos.distance(last), stride)
        {
            let p = &game.players[i];
            steps.0[i] = Some(Footfall {
                pos: pos - p.forward().perp() * (0.124 * side),
                yaw: p.yaw,
                left: side > 0.,
                running: request.clip == Run,
            });
        }
        let bank = wardrobe.0[motion.suit].bank.get().unwrap();
        motion.play(&mut player, bank, request, time.delta_secs());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interrupted_fades_conserve_pose_weight_and_drop_expired_tracks() {
        let (graph, nodes) =
            AnimationGraph::from_clips(NAMES.iter().map(|_| Handle::<AnimationClip>::default()));
        let mut graphs = Assets::default();
        let bank = Bank {
            graph: AnimationGraphHandle(graphs.add(graph)),
            nodes,
            lengths: [1.; NAMES.len()],
        };
        let mut player = AnimationPlayer::default();
        let mut motion = Motion::new(0, 0);
        let mut sample = |clip, dt| {
            motion.play(&mut player, &bank, Request::timed(clip, 0.2), dt);
            let mut weights = [0.; NAMES.len()];
            for (i, &node) in bank.nodes.iter().enumerate() {
                if let Some(active) = player.animation(node) {
                    weights[i] = active.weight();
                    assert!((0.0..=1.0).contains(&active.weight()));
                }
            }
            assert!((weights.iter().sum::<f32>() - 1.).abs() < 1e-5);
            weights
        };
        sample(Idle, TICK);
        let start = sample(Walk, TICK);
        assert_eq!(start, sample(Run, 0.));
        let moving = sample(Run, TICK);
        assert!(moving[Run as usize] > 0. && moving[Walk as usize] > 0.);
        assert_eq!(moving, sample(Idle, 0.));
        assert_eq!(sample(Idle, 0.3)[Idle as usize], 1.);
        assert_eq!(player.playing_animations().count(), 1);
    }

    #[test]
    fn motor_grip_is_retained_across_pickup_transport_and_installation() {
        let mut game = Game::lobby();
        let gestures = Gestures::default();
        game.players[0].action = Some(Action::Quest(quest::Task::Lift));
        game.players[0].progress = 1.;
        let pickup = Request::select(&game, 0, None, 0., &gestures);
        assert_eq!((pickup.clip, pickup.phase), (Lift, Some(0.5)));
        game.players[0].action = None;
        game.quest.motor = quest::Motor::Carried(0);
        assert_eq!(
            Request::select(&game, 0, Some(Lift), 0., &gestures).clip,
            Carry
        );
        game.players[0].speed = 1.5;
        assert_eq!(
            Request::select(&game, 0, Some(Carry), 0., &gestures).clip,
            Haul
        );
        game.players[0].speed = 0.;
        game.players[0].action = Some(Action::Quest(quest::Task::Fit));
        game.players[0].progress = 0.;
        let install = Request::select(&game, 0, Some(Carry), 0., &gestures);
        assert_eq!((install.clip, install.phase), (Lift, Some(0.5)));
    }

    #[test]
    fn strides_follow_metres_not_fps_and_preserve_support_on_sprint() {
        for hz in [30, 60, 144] {
            let mut motion = Motion::new(0, 0);
            let mut contacts = Vec::new();
            for clip in [Walk, Run, Limp, Haul] {
                let stride = clip.stride().unwrap();
                for _ in 0..hz {
                    if let Some(side) = motion.step(stride / hz as f32, stride) {
                        contacts.push(side);
                    }
                }
            }
            assert_eq!(contacts, [-1., 1., -1., 1., -1., 1., -1., 1.]);
            assert!((motion.gait - 0.25).abs() < 1e-4);
            assert_eq!(motion.step(12., 1.78), None);
        }
    }

    #[test]
    fn melee_contact_meets_authority_and_keeps_moving_between_ticks() {
        let mut game = Game::lobby();
        game.players[0].stance = Stance::Attacking;
        game.players[0].swing = IMPACT;
        let gestures = Gestures::default();
        for (kind, expected) in [
            (None, Punch),
            (Some(Supply::Knife), Slash),
            (Some(Supply::Axe), Chop),
            (Some(Supply::Spear), Thrust),
            (Some(Supply::Stick), Bash),
            (Some(Supply::Shovel), Dig),
            (Some(Supply::Pickaxe), Mine),
        ] {
            game.players[0].pack[EQUIPPED as usize] = kind.map(Stack::one);
            let req = |lag| Request::select(&game, 0, None, lag, &gestures);
            assert_eq!(req(TICK).clip, expected);
            assert!((req(TICK).phase.unwrap() * SWING_TICKS as f32 - IMPACT as f32).abs() < 1e-5);
            assert!(req(TICK * 0.5).phase > req(TICK).phase);
        }
    }

    #[test]
    fn held_tool_meets_the_face_on_the_paid_tick_and_recovers_between_hits() {
        use winter_sim::{sim::Input, trails::Trails};
        let mut game = Game::lobby();
        game.humans.fill(true);
        game.begin(None, 7397);
        game.start_if_confirmed(&[true; SEATS]);
        game.players[0].pos = island::map().rocks[0] + Vec2::Y * 1.8;
        game.players[0].pack[EQUIPPED as usize] = Some(Stack::one(Supply::Pickaxe));
        let mut inputs = [Input::default(); SEATS];
        inputs[0].activate = true;
        let trails = Trails::default();
        let gestures = Gestures::default();
        let phase = |g: &Game| Request::select(g, 0, None, 0., &gestures).phase.unwrap();
        for _ in 0..20 {
            game.step(&inputs, &trails);
        }
        let contact = f32::from(IMPACT) / f32::from(SWING_TICKS);
        assert!(phase(&game) < contact && game.workshop.strikes[0].is_none());
        game.step(&inputs, &trails);
        let hit = game.workshop.strikes[0].unwrap();
        assert!(hit.landing.is_none());
        assert!((phase(&game) - contact).abs() < 0.001);
        game.step(&inputs, &trails);
        assert!(phase(&game) > contact);
        game.step(&[Input::default(); SEATS], &trails);
        game.step(&inputs, &trails);
        assert!(phase(&game) < 0.1, "a new press starts a new windup");
        assert_eq!(game.workshop.strikes[0].unwrap().tick, hit.tick);
    }

    #[test]
    fn digging_uses_the_held_tool_and_sabotage_does_not_expose_a_role() {
        for action in [
            Action::Fronts(fronts::Task::Dig),
            Action::Quest(quest::Task::Dig),
        ] {
            assert!(work_tool(action, Some(Supply::Shovel)));
            assert!(!work_tool(action, None));
            assert_eq!(work(action, Some(Supply::Shovel)), (Dig, 3.));
        }
        assert_eq!(work(Action::BreakIce(0), Some(Supply::Pickaxe)), (Mine, 2.));
        assert_eq!(
            work(Action::Tamper(Site::Plane), None),
            work(Action::Patch(Site::Plane), None)
        );
        assert_eq!(work(Action::Cut(1), None), work(Action::Install(1), None));
    }
}
