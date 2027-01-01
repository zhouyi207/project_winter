use crate::{game::*, island, quest};
use bevy::prelude::Vec2;
use serde::{Deserialize, Serialize};

impl Site {
    pub const ALL: [Self; 5] = [
        Self::Generator,
        Self::Radio,
        Self::Bridge,
        Self::Plane,
        Self::Boat,
    ];
    pub const REACH: f32 = 2.25;

    pub fn name(self) -> &'static str {
        match self {
            Self::Generator => "发电站",
            Self::Radio => "电台",
            Self::Bridge => "断桥",
            Self::Plane => "飞机",
            Self::Boat => "救援船",
        }
    }

    pub fn position(self) -> Vec2 {
        island::map().sites[self as usize]
    }

    pub fn cost(self) -> &'static [(Supply, u16)] {
        use Supply::*;
        match self {
            Self::Generator | Self::Plane => &[(Cell, 2)],
            Self::Radio => &[],
            Self::Bridge => &[(Wood, 4), (Stone, 2)],
            Self::Boat => &[(Wood, 6), (Cell, 1)],
        }
    }
}

impl Route {
    pub fn name(self) -> &'static str {
        match self {
            Self::Car => "雪地车",
            Self::Plane => Site::Plane.name(),
            Self::Boat => Site::Boat.name(),
        }
    }

    pub fn position(self) -> Vec2 {
        match self {
            Self::Car => island::map().car,
            Self::Plane => Site::Plane.position(),
            Self::Boat => Site::Boat.position(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Projects {
    // Each project has at most two distinct ingredients, in Site::cost order.
    delivered: [[u16; 2]; Site::ALL.len()],
    transmitting: bool,
}

impl Game {
    pub fn remaining(&self, site: Site) -> impl Iterator<Item = (Supply, u16)> {
        site.cost()
            .iter()
            .zip(self.projects.delivered[site as usize])
            .filter_map(|(&(kind, required), delivered)| {
                (delivered < required).then_some((kind, required - delivered))
            })
    }

    pub fn built(&self, site: Site) -> bool {
        if site != Site::Bridge && self.fault[site as usize] > 0. {
            return false;
        }
        if site == Site::Radio {
            self.projects.transmitting
        } else {
            self.remaining(site).next().is_none()
        }
    }

    pub fn ready(&self) -> bool {
        self.built(Site::Radio)
            && self.built(Site::Generator)
            && self.signal >= GOAL
            && self.online() >= 2
            && quest::requirement(self, Route::Car).is_none()
    }

    pub fn escape_ready(&self, route: Route) -> bool {
        match route {
            Route::Car => self.ready(),
            Route::Boat => self.built(Site::Boat) && quest::requirement(self, route).is_none(),
            Route::Plane => {
                self.built(Site::Bridge)
                    && self.built(Site::Plane)
                    && !self.storm()
                    && quest::requirement(self, route).is_none()
            }
        }
    }

    pub(super) fn send_signal(&mut self) {
        if !self.built(Site::Radio) || !self.built(Site::Generator) {
            return;
        }
        let rate = match self.online() {
            3 => 1.5,
            2 => 1.,
            _ => -1.25,
        };
        self.signal = (self.signal + rate * TICK).clamp(0., GOAL);
    }

    pub fn sabotage(&self, i: usize) -> Option<Action> {
        if let Some(task) = self.fault_action(i) {
            return Some(task);
        }
        let t = self.near_tower(i)?;
        (self.is_spy(i) && self.cooldown <= 0. && self.powered(t)).then_some(Action::Cut(t))
    }

    pub(super) fn work_prompt(&self, seat: usize) -> Option<Interaction> {
        use Interaction::{Missing, Notice, Work};
        let p = &self.players[seat];
        if let Some(t) = self.near_tower(seat) {
            return if self.lock[t] > 0. {
                Some(Notice("信号塔锁定"))
            } else if self.power[t] == CAPACITY {
                Some(Notice("信号塔已供电"))
            } else if !p.has(Supply::Cell) {
                Some(Notice("缺动力电池"))
            } else {
                Some(Work(Action::Install(t)))
            };
        }
        let route = if self.near_car(seat) {
            Route::Car
        } else {
            let site = Site::ALL
                .into_iter()
                .find(|s| s.position().distance_squared(p.pos) <= Site::REACH * Site::REACH)?;
            if self.fault[site as usize] > 0. {
                return Some(Notice("设施故障 · 暂停运行"));
            }
            if site == Site::Radio {
                return Some(if !self.built(Site::Generator) {
                    Notice("电台断电 · 请修复发电站")
                } else if let Some(msg) = quest::requirement(self, Route::Car) {
                    Notice(msg)
                } else if self.online() < 2 {
                    Notice("信号中断 · 需要两座在线信号塔")
                } else if !self.projects.transmitting {
                    Work(Action::Transmit)
                } else if self.ready() {
                    Notice("求救信号已送达 · 前往雪地车")
                } else {
                    Notice("正在发送求救信号 · 保持两塔在线")
                });
            }
            if site == Site::Plane && !self.built(Site::Bridge) {
                return Some(Notice("先修复断桥，进入机场"));
            }
            if !self.built(site) {
                return Some(match self.remaining(site).find(|&(kind, _)| p.has(kind)) {
                    Some((kind, _)) => Work(Action::Deliver(site, kind)),
                    None => Missing(site),
                });
            }
            match site {
                Site::Generator => {
                    return Some(Notice(
                        quest::requirement(self, Route::Car)
                            .unwrap_or("供电正常 · 在电台发送求救信号"),
                    ));
                }
                Site::Bridge => return Some(Notice("桥已修复 · 过桥前往机场")),
                Site::Plane => Route::Plane,
                Site::Boat => Route::Boat,
                Site::Radio => unreachable!(),
            }
        };
        Some(if self.is_spy(seat) {
            Notice("潜伏者无法撤离")
        } else if let Some(msg) = crate::evac::notice(self, route) {
            Notice(msg)
        } else if let Some(msg) = quest::requirement(self, route) {
            Notice(msg)
        } else if self.escape_ready(route) {
            Work(Action::Depart(route))
        } else if route == Route::Plane {
            Notice("暴风雪停航")
        } else {
            Notice("等待求救信号")
        })
    }

    pub(super) fn transmit(&mut self) {
        self.projects.transmitting = true;
    }

    // work_prompt is re-evaluated for each seat before every progress step,
    // including the settling tick; another player can have delivered first.
    pub(super) fn deliver(&mut self, seat: usize, site: Site, kind: Supply) {
        let (slot, &(_, cost)) = site
            .cost()
            .iter()
            .enumerate()
            .find(|(_, (k, _))| *k == kind)
            .unwrap();
        let paid = &mut self.projects.delivered[site as usize][slot];
        let person = &mut self.players[seat];
        let quantity = person.count(kind).min(cost - *paid);
        person.consume(kind, quantity);
        *paid += quantity;
    }
}
