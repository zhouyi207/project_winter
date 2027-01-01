use crate::{cabin, clock::HZ, fronts, game::*, obstacles, scout};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

const CHARGE: u16 = (90 * HZ) as u16;
const REACH: f32 = 1.9;
const DEBATE: u64 = 35 * HZ;
const BAN: u64 = 120 * HZ;
pub const TRACES: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phrase {
    Gather,
    Danger,
    Help,
    Supplies,
}

impl Phrase {
    pub const ALL: [Self; 4] = [Self::Gather, Self::Danger, Self::Help, Self::Supplies];

    pub fn label(self) -> &'static str {
        match self {
            Self::Gather => "来我这里集合",
            Self::Danger => "危险，快撤退",
            Self::Help => "受伤，需要救援",
            Self::Supplies => "这里有物资",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    Tune(u8),
    Recharge,
    Say(Phrase, bool),
    Inspect(u8, u64),
    CheckBody(u8),
    Propose { seat: u8, revoke: bool },
    Vote { deadline: u64, yes: bool },
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Radio {
    pub channel: u8,
    charge: u16,
}

impl Default for Radio {
    fn default() -> Self {
        Self {
            channel: 1,
            charge: CHARGE,
        }
    }
}

impl Radio {
    pub fn percent(self) -> u16 {
        (u32::from(self.charge) * 100).div_ceil(u32::from(CHARGE)) as u16
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Call {
    pub phrase: Phrase,
    pub pos: Option<Vec2>,
    pub radio: bool,
    pub sent: u64,
    heard: u8,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Witness {
    pub when: u64,
    pub victim: Option<u8>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Trace {
    pub pos: Vec2,
    pub cut: bool,
    pub when: u64,
    #[serde(skip)]
    impact: bool,
    #[serde(skip)]
    snow: Option<u32>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Body {
    pub seat: u8,
    pub pack: [Option<Stack>; SLOTS as usize],
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Clue {
    Cable,
    Impact,
    Blood,
    Unknown,
}

impl Clue {
    pub fn label(self) -> &'static str {
        match self {
            Self::Cable => "断线有切口，疑似人为破坏",
            Self::Impact => "发现打击伤迹",
            Self::Blood => "血迹，伤因不明",
            Self::Unknown => "未见明显外伤",
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Report {
    pub clue: Clue,
    pub when: u64,
    pub body: Option<Body>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Poll {
    pub target: usize,
    pub revoke: bool,
    pub deadline: u64,
    pub ballots: [Option<bool>; SEATS],
    pub yes: u8,
    pub no: u8,
    pub needed: u8,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Exile {
    pub seat: usize,
    pub until: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct State {
    pub radios: [Radio; SEATS],
    calls: [Option<Call>; SEATS],
    traces: [Option<Trace>; TRACES],
    pub seen: [[Option<Witness>; SEATS]; SEATS],
    pub reports: [Option<Report>; SEATS],
    pub poll: Option<Poll>,
    pub exile: Option<Exile>,
    pub recess: u64,
    pub decision: Option<(usize, Verdict)>,
    #[serde(skip)]
    previous_hp: [f32; SEATS],
    #[serde(skip)]
    wounds: [Option<(u64, Clue)>; SEATS],
    #[serde(skip)]
    fallen: [Option<(u64, Clue)>; SEATS],
    #[serde(skip)]
    next_fix: [u64; SEATS],
    #[serde(skip)]
    last_hearing: u64,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Verdict {
    Exiled,
    Reinstated,
    Dismissed,
}

pub fn age(g: &Game, when: u64) -> u64 {
    g.clock.ticks.saturating_sub(when) / HZ
}

pub fn remaining(g: &Game, until: u64) -> u64 {
    until.saturating_sub(g.clock.ticks).div_ceil(HZ)
}

pub fn exiled(g: &Game, i: usize) -> bool {
    g.social.exile.is_some_and(|e| e.seat == i)
}

pub fn radio_active(g: &Game, i: usize) -> bool {
    i < SEATS
        && g.phase == Phase::Playing
        && g.active(i)
        && g.players[i].has(Supply::Radio)
        && g.social.radios[i].charge > 0
        && g.social.radios[i].channel != 0
        && !fronts::interference(g)
}

pub fn gain(g: &Game, from: usize, to: usize, radio: bool) -> f32 {
    if from >= SEATS || to >= SEATS || from == to || g.phase != Phase::Playing {
        return 0.;
    }
    if radio {
        return if radio_active(g, from)
            && radio_active(g, to)
            && g.social.radios[from].channel == g.social.radios[to].channel
        {
            1.
        } else {
            0.
        };
    }
    let a = &g.players[from];
    let b = &g.players[to];
    let ghost = |p: &Person| p.hp <= 0. && p.rescue <= 0.;
    if ghost(a) != ghost(b) || g.aboard(from) || g.aboard(to) || !scout::same_room(a.pos, b.pos) {
        return 0.;
    }
    scout::gain(g, to, a.pos, 14.)
}

pub(super) fn broadcast(g: &mut Game, i: usize) {
    if !radio_active(g, i) {
        return;
    }
    if g.clock.ticks >= g.social.next_fix[i] {
        scout::report(g, i);
        g.social.next_fix[i] = g.clock.ticks + HZ;
    }
    g.social.radios[i].charge -= 1;
}

pub(super) fn use_radio(g: &mut Game, i: usize) {
    if i < SEATS {
        issue(g, i, Command::Tune((g.social.radios[i].channel + 1) % 4));
    }
}

pub fn call(g: &Game, me: usize, sender: usize) -> Option<Call> {
    g.social.calls[sender].filter(|c| c.heard & (1 << me) != 0)
}

pub fn ready_to_call(g: &Game, i: usize) -> bool {
    g.social.calls[i].is_none_or(|c| age(g, c.sent) >= 2)
}

fn say(g: &mut Game, i: usize, phrase: Phrase, radio: bool) {
    if !ready_to_call(g, i) || (radio && !radio_active(g, i)) {
        return;
    }
    // Resolve recipients once. Walking closer or tuning in later never reveals
    // an earlier message, and a marker stays where its sender spoke.
    let mut heard = 1 << i;
    for j in 0..SEATS {
        if gain(g, i, j, radio) > 0. {
            heard |= 1 << j;
        }
    }
    let pos = (!radio || (!g.indoors(i) && !g.storm())).then_some(g.players[i].pos);
    g.social.calls[i] = Some(Call {
        phrase,
        pos,
        radio,
        sent: g.clock.ticks,
        heard,
    });
    if radio {
        broadcast(g, i);
        g.social.radios[i].charge = g.social.radios[i].charge.saturating_sub(HZ as u16 - 1);
    }
}

fn witness(g: &mut Game, actor: usize, victim: Option<usize>) {
    for i in 0..SEATS {
        if i != actor
            && g.active(i)
            && g.visible_to(i, actor)
            && victim.is_none_or(|j| g.visible_to(i, j))
        {
            g.social.seen[i][actor] = Some(Witness {
                when: g.clock.ticks,
                victim: victim.map(|j| j as u8),
            });
        }
    }
}

fn record(g: &mut Game, i: usize, cut: bool, impact: bool) {
    // A flurry of hits cannot evict all the cut wires from the island.
    let snow = (!cut && !g.indoors(i)).then_some(g.scout.snow);
    let pool = if cut {
        &mut g.social.traces[..3]
    } else {
        &mut g.social.traces[3..]
    };
    let slot = pool
        .iter_mut()
        .min_by_key(|entry| entry.map(|t| t.when))
        .unwrap();
    *slot = Some(Trace {
        pos: g.players[i].pos,
        when: g.clock.ticks,
        cut,
        impact,
        snow,
    });
}

pub(super) fn strike(g: &mut Game, attacker: usize, victim: usize) {
    witness(g, attacker, Some(victim));
    record(g, victim, false, true);
    g.social.wounds[victim] = Some((g.clock.ticks, Clue::Impact));
}

pub(super) fn sabotage(g: &mut Game, i: usize) {
    witness(g, i, None);
    record(g, i, true, false);
}

pub fn trace(g: &Game, me: usize, slot: usize) -> Option<Trace> {
    g.social.traces[slot].filter(|t| scout::sees(g, me, t.pos))
}

pub fn nearby_trace(g: &Game, me: usize) -> Option<(u8, Trace)> {
    let pos = g.players[me].pos;
    (0..TRACES)
        .filter_map(|slot| {
            let t = g.social.traces[slot]?;
            let d = t.pos.distance_squared(pos);
            (d <= REACH * REACH && obstacles::reachable(pos, t.pos)).then_some((slot as u8, t, d))
        })
        .min_by(|a, b| a.2.total_cmp(&b.2).then(b.1.when.cmp(&a.1.when)))
        .map(|(slot, t, _)| (slot, t))
}

pub fn nearby_body(g: &Game, me: usize) -> Option<usize> {
    let pos = g.players[me].pos;
    g.players
        .iter()
        .enumerate()
        .filter_map(|(j, p)| {
            if me == j || p.hp > 0. || g.aboard(j) {
                return None;
            }
            let d = pos.distance_squared(p.pos);
            (d <= REACH * REACH && obstacles::reachable(pos, p.pos)).then_some((j, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(j, _)| j)
}

fn evidence(g: &mut Game) {
    let now = g.clock.ticks;
    for slot in &mut g.social.traces {
        if slot.is_some_and(|t| match t.snow {
            None => now - t.when >= 180 * HZ,
            Some(snow) => u64::from(g.scout.snow.wrapping_sub(snow)) >= 150 * HZ,
        }) {
            *slot = None;
        }
    }
    for i in 0..SEATS {
        let hp = g.players[i].hp;
        // Small losses to hunger and cold aren't traumatic injuries. A direct
        // weapon hit was already recorded at the exact point of impact.
        if g.social.previous_hp[i] - hp >= 1. && g.social.wounds[i].is_none_or(|(t, _)| now - t > 1)
        {
            record(g, i, false, false);
            g.social.wounds[i] = Some((now, Clue::Blood));
        }
        g.social.previous_hp[i] = hp;
        if hp > 0. {
            g.social.fallen[i] = None;
        } else if g.social.fallen[i].is_none() {
            let clue = g.social.wounds[i]
                .filter(|(t, _)| now - t <= 2 * HZ)
                .map_or(Clue::Unknown, |(_, c)| c);
            g.social.fallen[i] = Some((now, clue));
        }
        for seen in &mut g.social.seen[i] {
            if seen.is_some_and(|w| now - w.when >= 180 * HZ) {
                *seen = None;
            }
        }
    }
}

pub fn at_council(g: &Game, i: usize) -> bool {
    g.active(i) && !exiled(g, i) && cabin::inside(g.players[i].pos)
}

pub fn may_propose(g: &Game, i: usize, target: usize) -> bool {
    target < SEATS
        && i != target
        && at_council(g, i)
        && g.active(target)
        && g.social.poll.is_none()
        && g.clock.ticks >= g.social.recess
        && g.social.exile.is_none_or(|e| e.seat == target)
}

fn open(g: &mut Game, i: usize, target: usize, revoke: bool) {
    if !may_propose(g, i, target) || revoke != exiled(g, target) {
        return;
    }
    let mut poll = Poll {
        target,
        revoke,
        deadline: g.clock.ticks + DEBATE,
        ballots: [None; SEATS],
        yes: 0,
        no: 0,
        needed: 0,
    };
    poll.ballots[i] = Some(true);
    count(g, &mut poll);
    g.social.poll = Some(poll);
}

// The accused cannot vote. Absent human members can return to the cabin;
// bots delegate to a human majority unless they saw the incident themselves.
fn count(g: &Game, poll: &mut Poll) {
    let eligible = |i| i != poll.target && g.active(i) && !exiled(g, i);
    let mut humans = 0;
    let mut support = 0;
    let mut members = 0;
    for i in 0..SEATS {
        if !eligible(i) {
            poll.ballots[i] = None;
            continue;
        }
        members += 1;
        if g.humans[i] {
            humans += 1;
            support += u8::from(poll.ballots[i] == Some(true));
        }
    }
    poll.needed = members / 2 + 1;
    if poll.deadline - g.clock.ticks <= DEBATE - 4 * HZ {
        // When the accused is the last human, bots can deliberate on a
        // first-hand account presented in the station instead of waiting for
        // an endorsement only the accused could give.
        let testimony = humans == 0
            && !poll.revoke
            && (0..SEATS).any(|i| {
                eligible(i)
                    && poll.ballots[i] == Some(true)
                    && g.social.seen[i][poll.target].is_some()
            });
        for i in 0..SEATS {
            if !g.humans[i] && eligible(i) {
                let saw = g.social.seen[i][poll.target].is_some();
                poll.ballots[i] =
                    (testimony || (saw && !poll.revoke) || support * 2 > humans).then_some(true);
            }
        }
    }
    poll.yes = poll.ballots.iter().filter(|b| **b == Some(true)).count() as u8;
    poll.no = poll.ballots.iter().filter(|b| **b == Some(false)).count() as u8;
}

fn close(g: &mut Game, seat: usize, verdict: Verdict) {
    g.social.poll = None;
    g.social.decision = Some((seat, verdict));
    g.social.last_hearing = g.clock.ticks;
}

fn council_tick(g: &mut Game) {
    let now = g.clock.ticks;
    if now >= g.social.last_hearing + 6 * HZ {
        g.social.decision = None;
    }
    if let Some(e) = g.social.exile
        && (now >= e.until
            || g.aboard(e.seat)
            || (g.players[e.seat].hp <= 0. && g.players[e.seat].rescue <= 0.))
    {
        g.social.exile = None;
        close(g, e.seat, Verdict::Reinstated);
    }
    if let Some(mut poll) = g.social.poll {
        if now >= poll.deadline
            || !g.active(poll.target)
            || !(0..SEATS).any(|i| i != poll.target && g.active(i))
        {
            close(g, poll.target, Verdict::Dismissed);
            g.social.recess = now + 10 * HZ;
        } else {
            count(g, &mut poll);
            if poll.yes >= poll.needed && poll.deadline - now <= DEBATE - 4 * HZ {
                g.social.exile = (!poll.revoke).then_some(Exile {
                    seat: poll.target,
                    until: now + BAN,
                });
                close(
                    g,
                    poll.target,
                    if poll.revoke {
                        Verdict::Reinstated
                    } else {
                        Verdict::Exiled
                    },
                );
                if poll.revoke {
                    g.social.recess = now + 10 * HZ;
                }
            } else {
                g.social.poll = Some(poll);
            }
        }
    } else if g.social.exile.is_none() && now >= g.social.recess {
        // A bot must actually have been a witness and reached the station;
        // neither the spy flag nor a distant player's injuries count as proof.
        for i in 0..SEATS {
            if g.humans[i] || !at_council(g, i) {
                continue;
            }
            if let Some(j) = (0..SEATS).find(|&j| {
                g.active(j) && g.social.seen[i][j].is_some_and(|w| w.when > g.social.last_hearing)
            }) {
                open(g, i, j, false);
                break;
            }
        }
    }
    if let Some(e) = g.social.exile {
        let p = &mut g.players[e.seat];
        if cabin::inside(p.pos) {
            p.interrupt();
            p.pos = cabin::DOOR + Vec2::Y;
            p.speed = 0.;
        }
    }
}

pub(super) fn motion(g: &Game, i: usize, velocity: Vec2) -> Vec2 {
    if exiled(g, i)
        && cabin::near_door(g.players[i].pos)
        && velocity.y < 0.
        && (g.players[i].pos + velocity * TICK).y <= cabin::DOOR.y + obstacles::RADIUS
    {
        return vec2(velocity.x, 0.);
    }
    velocity
}

pub(super) fn tick(g: &mut Game) {
    evidence(g);
    council_tick(g);
    for i in 0..SEATS {
        if g.social.calls[i].is_some_and(|c| age(g, c.sent) >= 12) {
            g.social.calls[i] = None;
        }
        if at_council(g, i) && g.players[i].has(Supply::Radio) {
            let r = &mut g.social.radios[i];
            r.charge = (r.charge + 8).min(CHARGE);
        }
    }
}

pub(super) fn issue(g: &mut Game, i: usize, command: Command) {
    if i >= SEATS || g.phase != Phase::Playing || !g.active(i) {
        return;
    }
    match command {
        Command::Tune(channel) if channel <= 3 && g.players[i].has(Supply::Radio) => {
            if channel != g.social.radios[i].channel {
                g.social.radios[i].channel = channel;
                g.scout.feedback(i, scout::SoundKind::Radio);
            }
        }
        Command::Recharge
            if g.players[i].has(Supply::Radio)
                && g.social.radios[i].charge < CHARGE
                && !cabin::inside(g.players[i].pos)
                && (0..EQUIPPED).any(|s| g.players[i].slot(s) == Some(Supply::Cell)) =>
        {
            g.players[i].consume(Supply::Cell, 1);
            g.social.radios[i].charge = CHARGE;
            g.scout.feedback(i, scout::SoundKind::PowerOn);
        }
        Command::Say(phrase, radio) => say(g, i, phrase, radio),
        Command::Inspect(slot, when) => {
            if let Some((index, t)) = nearby_trace(g, i)
                && index == slot
                && t.when == when
            {
                let clue = if t.cut {
                    Clue::Cable
                } else if t.impact {
                    Clue::Impact
                } else {
                    Clue::Blood
                };
                g.social.reports[i] = Some(Report {
                    clue,
                    when,
                    body: None,
                });
            }
        }
        Command::CheckBody(seat) => {
            let j = seat as usize;
            if nearby_body(g, i) == Some(j) {
                let (when, clue) = g.social.fallen[j].unwrap_or((g.clock.ticks, Clue::Unknown));
                g.social.reports[i] = Some(Report {
                    clue,
                    when,
                    body: Some(Body {
                        seat,
                        pack: g.players[j].pack,
                    }),
                });
            }
        }
        Command::Propose { seat, revoke } => open(g, i, seat as usize, revoke),
        Command::Vote { deadline, yes } if at_council(g, i) => {
            if let Some(poll) = &mut g.social.poll
                && poll.target != i
                && poll.deadline == deadline
                && g.clock.ticks < deadline
            {
                poll.ballots[i] = Some(yes);
            }
        }
        _ => {}
    }
}

pub fn redact(g: &mut Game, i: usize) {
    for j in 0..SEATS {
        if j != i {
            g.social.seen[j].fill(None);
            g.social.reports[j] = None;
            g.social.radios[j] = Radio {
                channel: 0,
                charge: 0,
            };
            if let Some(poll) = &mut g.social.poll {
                poll.ballots[j] = None;
            }
        }
        g.social.calls[j] = call(g, i, j).map(|c| Call { heard: 1 << i, ..c });
    }
    for n in 0..TRACES {
        g.social.traces[n] = trace(g, i, n);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing() -> Game {
        let mut g = Game::lobby();
        g.phase = Phase::Playing;
        g.players[0].pos = BASE;
        g.players[1].pos = BASE + Vec2::X;
        g
    }

    #[test]
    fn walls_rooms_and_ghosts_isolate_local_chat_but_radio_needs_two_live_sets() {
        let mut g = playing();
        assert!(gain(&g, 0, 1, false) > 0.);
        g.players[1].pos = cabin::DOOR + Vec2::Y;
        assert_eq!(gain(&g, 0, 1, false), 0.);
        g.players[0].store(Supply::Radio);
        assert_eq!(gain(&g, 0, 1, true), 0.);
        g.players[1].store(Supply::Radio);
        assert!(gain(&g, 0, 1, true) > 0.);
        use_radio(&mut g, 1);
        assert_eq!(gain(&g, 0, 1, true), 0.);
        issue(&mut g, 1, Command::Tune(1));
        g.fronts.event = Some(fronts::Event::Static);
        assert_eq!(gain(&g, 0, 1, true), 0.);
        g.fronts.event = None;
        g.social.radios[1].charge = 1;
        broadcast(&mut g, 1);
        assert_eq!(gain(&g, 0, 1, true), 0.);
        g.players[1].store(Supply::Cell);
        issue(&mut g, 1, Command::Recharge);
        assert!(!g.players[1].has(Supply::Cell));
        assert!(gain(&g, 0, 1, true) > 0.);
        g.players[1].pos = BASE;
        g.players[1].hp = 0.;
        assert_eq!(gain(&g, 0, 1, false), 0.);
        assert_eq!(gain(&g, 1, 0, true), 0.);
    }

    #[test]
    fn witnesses_and_calls_do_not_follow_a_late_arrival() {
        let mut g = playing();
        g.humans.fill(true);
        g.players[2].pos = BASE + Vec2::Y;
        strike(&mut g, 1, 2);
        g.players[2].fall();
        tick(&mut g);
        issue(&mut g, 0, Command::CheckBody(2));
        assert!(matches!(
            g.social.reports[0],
            Some(Report {
                clue: Clue::Impact,
                body: Some(Body { seat: 2, .. }),
                ..
            })
        ));
        assert_eq!(g.social.seen[0][1].unwrap().victim, Some(2));
        issue(&mut g, 0, Command::Say(Phrase::Help, false));
        assert!(call(&g, 1, 0).is_some());
        g.players[3].pos = BASE;
        assert!(call(&g, 3, 0).is_none());
        let (slot, t) = nearby_trace(&g, 3).unwrap();
        issue(&mut g, 3, Command::Inspect(slot, t.when + 1));
        assert!(g.social.reports[3].is_none());
        issue(&mut g, 3, Command::Inspect(slot, t.when));
        redact(&mut g, 3);
        assert!(g.social.seen.iter().flatten().all(Option::is_none));
        assert!(g.social.reports[0].is_none());
        assert!(matches!(
            g.social.reports[3],
            Some(Report {
                clue: Clue::Impact,
                body: None,
                ..
            })
        ));
        assert!(g.social.calls[0].is_none());
    }

    #[test]
    fn solo_exile_ejects_from_cabin_and_repeal_reopens_door() {
        let mut g = playing();
        issue(
            &mut g,
            0,
            Command::Propose {
                seat: 1,
                revoke: false,
            },
        );
        g.clock.ticks += 4 * HZ;
        tick(&mut g);
        assert!(exiled(&g, 1));
        assert!(!cabin::inside(g.players[1].pos));
        g.players[1].pos = cabin::DOOR + Vec2::Y * 0.1;
        assert_eq!(motion(&g, 1, -Vec2::Y), Vec2::ZERO);
        issue(
            &mut g,
            0,
            Command::Propose {
                seat: 1,
                revoke: true,
            },
        );
        g.clock.ticks += 4 * HZ;
        tick(&mut g);
        assert_eq!(motion(&g, 1, -Vec2::Y), -Vec2::Y);
    }

    #[test]
    fn bot_proposal_requires_eyewitness_not_role_or_distant_trace() {
        let mut g = playing();
        g.spy = Some(0);
        g.clock.ticks = 1;
        g.players[0].pos = cabin::DOOR + Vec2::Y;
        sabotage(&mut g, 0);
        tick(&mut g);
        assert!(g.social.poll.is_none());
        g.players[0].pos = BASE;
        sabotage(&mut g, 0);
        tick(&mut g);
        assert_eq!(g.social.poll.unwrap().target, 0);
        g.clock.ticks += 4 * HZ;
        tick(&mut g);
        assert!(exiled(&g, 0));
    }

    #[test]
    fn ballot_is_private_and_requires_a_current_vote_inside_the_station() {
        let mut g = playing();
        g.humans.fill(true);
        g.players[3].fall();
        issue(
            &mut g,
            0,
            Command::Propose {
                seat: 1,
                revoke: false,
            },
        );
        let poll = g.social.poll.unwrap();
        assert_eq!(poll.needed, 2);
        let vote = Command::Vote {
            deadline: poll.deadline,
            yes: true,
        };
        issue(&mut g, 1, vote);
        issue(&mut g, 2, vote);
        g.players[2].pos = BASE;
        issue(
            &mut g,
            2,
            Command::Vote {
                deadline: poll.deadline + 1,
                yes: true,
            },
        );
        g.clock.ticks += 4 * HZ;
        tick(&mut g);
        assert_eq!(g.social.poll.unwrap().yes, 1);
        let mut frame = g.clone();
        redact(&mut frame, 2);
        assert_eq!(frame.social.poll.unwrap().ballots, [None; SEATS]);
        issue(&mut g, 2, vote);
        tick(&mut g);
        assert!(exiled(&g, 1));
        g.clock.ticks += BAN;
        tick(&mut g);
        assert!(!exiled(&g, 1));
    }
}
