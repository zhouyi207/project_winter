use super::*;
use crate::menu::Mode;

// Only the authority has an overstep clock. Visitors receive every second
// tick, sometimes in bursts; start their next segment at the displayed pose.
#[derive(Default)]
pub(super) struct Positions {
    tick: Option<u64>,
    from: [Vec2; SEATS],
    to: [Vec2; SEATS],
    span: f32,
    phase: f32,
    bunk: [f32; SEATS],
}

impl Positions {
    pub(super) fn update(
        &mut self,
        frame: &mut Frame,
        game: &Game,
        desk: &Desk,
        cut: bool,
        dt: f32,
        overstep: f32,
    ) {
        let tick = game.elapsed_ticks();
        let gap = self.tick.and_then(|last| tick.checked_sub(last));
        let reset = cut || gap.is_none_or(|n| n > 8);
        frame.since = self.tick.filter(|_| !reset && game.phase == Phase::Playing);
        if !reset && desk.frozen() {
            return;
        }
        self.tick = Some(tick);
        let guest = desk.mode == Mode::Guest;
        if reset || gap != Some(0) {
            for (i, p) in game.players.iter().enumerate() {
                let room = Room::at(p.pos);
                let jump =
                    reset || room != frame.rooms[i] || self.to[i].distance_squared(p.pos) > 4.;
                self.from[i] = if jump {
                    p.pos
                } else if guest {
                    self.from[i].lerp(self.to[i], self.phase)
                } else {
                    self.to[i]
                };
                self.to[i] = p.pos;
                frame.rooms[i] = if game.phase == Phase::Lobby {
                    Room::Outside
                } else {
                    room
                };
                if jump {
                    self.bunk[i] = f32::from(p.stance == Stance::Sleeping);
                }
            }
            self.span = gap.unwrap_or(1).clamp(1, 3) as f32 * TICK;
            self.phase = 0.;
        }
        self.phase = if reset || game.phase != Phase::Playing {
            1.
        } else if guest {
            (self.phase + dt / self.span).min(1.)
        } else {
            1. - (1. - overstep) * TICK / self.span
        };
        frame.lag = self.span * (1. - self.phase);
        for (i, p) in game.players.iter().enumerate() {
            let standing = self.from[i].lerp(self.to[i], self.phase);
            // The physics footprint stays beside the ladder throughout the climb.
            let direction = if p.stance == Stance::Sleeping {
                1.
            } else {
                -1.
            };
            let u = (self.bunk[i] + direction * dt / 0.56).clamp(0., 1.);
            self.bunk[i] = u;
            frame.bunk[i] = u * u * (3. - 2. * u);
            frame.pos[i] = standing.lerp(cabin::BED, frame.bunk[i]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winter_sim::{sim::Input, trails::Trails};

    #[test]
    fn fixed_samples_move_evenly_at_120_hz_and_pause_without_advancing() {
        let mut game = Game::lobby();
        game.phase = Phase::Playing;
        game.humans.fill(true);
        let mut desk = Desk::new(Mode::Solo);
        let mut frame = Frame::default();
        let mut samples = Positions::default();
        let trails = Trails::default();
        let dt = TICK / 4.;
        let start = game.players[0].pos;
        samples.update(&mut frame, &game, &desk, true, dt, 0.);
        for n in 0..12 {
            if n % 4 == 0 {
                game.step(&[Input::default(); SEATS], &trails);
                game.players[0].pos.x += 0.1;
            }
            samples.update(&mut frame, &game, &desk, false, dt, (n % 4) as f32 / 4.);
            assert!((frame.pos[0].x - start.x - n as f32 * 0.025).abs() < 1e-5);
        }
        desk.paused = true;
        let last = frame.pos[0];
        samples.update(&mut frame, &game, &desk, false, dt, 0.);
        assert_eq!(frame.pos[0], last);
    }

    #[test]
    fn missed_guest_packet_interpolates_but_a_reset_does_not_cross_rooms() {
        let mut game = Game::lobby();
        game.phase = Phase::Playing;
        game.humans.fill(true);
        let desk = Desk::new(Mode::Guest);
        let mut frame = Frame::default();
        let mut samples = Positions::default();
        let trails = Trails::default();
        samples.update(&mut frame, &game, &desk, true, TICK, 0.);
        for _ in 0..4 {
            game.step(&[Input::default(); SEATS], &trails);
        }
        game.players[0].pos.x = 0.6;
        for k in 1..=3 {
            samples.update(&mut frame, &game, &desk, false, TICK, 0.);
            assert!((frame.pos[0].x - 0.2 * k as f32).abs() < 1e-5);
        }
        game.players[0].pos = cabin::BED;
        game.players[0].stance = Stance::Sleeping;
        samples.update(&mut frame, &game, &desk, true, TICK, 0.);
        assert_eq!(frame.pos[0], cabin::BED);
        assert_eq!(frame.bunk[0], 1.);
    }
}
