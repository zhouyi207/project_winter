use super::*;
use crate::career::{
    Action as Choose, Badge, CODE, Career, Dye, Gear, Item, Section, Slot, Trade, WELCOME,
};

const SUITS: [&str; SEATS] = ["落日橙", "冰湖青", "麦穗金", "暮山紫"];
const WIDTH: f32 = 536.;

fn open(section: Section) -> Menu {
    Menu::Open(Panel::Career(section))
}

fn button(
    ui: &mut ChildSpawnerCommands,
    k: &Kit,
    node: Node,
    action: Choose,
    label: &str,
    active: bool,
) {
    ui.spawn(k.button(node, Menu::Career(action), label, active));
}

pub(super) fn show(
    ui: &mut ChildSpawnerCommands,
    k: &Kit,
    section: Section,
    career: &Career,
    prefs: &Settings,
) {
    use Section::*;
    match section {
        Profile => profile(ui, k, career, prefs),
        Rewards => rewards(ui, k, career),
        Redeem => redeem(ui, k, career),
        _ => {
            ui.spawn(k.plate(rect(56., 106., WIDTH, 620.)))
                .with_children(|p| match section {
                    Store => store(p, k, career),
                    Confirm(item, kind) => confirm(p, k, career, item, kind),
                    _ => wardrobe(p, k, section, career, prefs),
                });
            // The standing rig, including its waving hand, fits above this strip.
            ui.spawn(k.plate(rect(675., 673., 370., 54.)))
                .with_children(|p| {
                    for (x, step, label) in [(7., -1, "左转"), (259., 1, "右转")] {
                        p.spawn(k.tab(
                            rect(x, 5., 104., 44.),
                            Menu::Career(Choose::Turn(step)),
                            label,
                            false,
                        ));
                    }
                    p.spawn(middle(rect(111., 0., 148., 54.)))
                        .with_child(k.text(
                            if section.store() {
                                "试戴"
                            } else {
                                SUITS[prefs.suit]
                            },
                            18.,
                            ICE,
                        ));
                });
        }
    }
}

fn sample(p: &mut ChildSpawnerCommands, x: f32, y: f32, width: f32, color: Color) {
    p.spawn(tile(rect(x, y, width, width * 0.65), color, 0.));
    p.spawn(tile(
        rect(x, y + width * 0.44, width, width * 0.08),
        WHITE,
        0.,
    ));
}

fn wardrobe(p: &mut ChildSpawnerCommands, k: &Kit, section: Section, c: &Career, prefs: &Settings) {
    use Section::*;
    p.spawn(k.heading(32., 22., "行装", 36., WHITE));
    button(
        p,
        k,
        rect(370., 26., 132., 46.),
        Choose::Shuffle,
        "随机搭配",
        false,
    );
    for (i, (target, name)) in [
        (Wardrobe, "外套"),
        (Gear, "配饰"),
        (Sets, "搭配"),
        (Profile, "档案"),
    ]
    .into_iter()
    .enumerate()
    {
        p.spawn(k.tab(
            rect(24. + i as f32 * 124., 88., 116., 46.),
            open(target),
            name,
            section == target,
        ));
    }
    match section {
        Wardrobe => {
            for (i, suit) in SUITS.into_iter().enumerate() {
                let y = 163. + 88. * i as f32;
                sample(p, 36., y + 4., 77., swatch(i));
                p.spawn(k.heading(137., y + 10., suit, 25., WHITE));
                if prefs.suit == i {
                    p.spawn(k.label(412., y + 15., "已穿上", 18., MINT));
                } else {
                    button(
                        p,
                        k,
                        rect(376., y + 4., 126., 48.),
                        Choose::Suit(i),
                        "换上",
                        false,
                    );
                }
            }
            p.spawn(k.label(36., 537., "外套颜色联机可见，自动保存", 18., ICE));
        }
        Gear => gear(p, k, c),
        Sets => sets(p, k, c, prefs),
        _ => unreachable!(),
    }
}

// Read across a fabric sample to compare both accessories at the same price.
fn fabrics(p: &mut ChildSpawnerCommands, k: &Kit, c: &Career, shop: bool) {
    let top = if shop { 107. } else { 158. };
    p.spawn(k.label(34., top, "配色", 17., ICE));
    p.spawn(k.label(164., top, "单价", 17., ICE));
    for slot in Slot::ALL {
        let x = 242. + slot as usize as f32 * 134.;
        p.spawn(middle(rect(x, top - 4., 126., 32.)))
            .with_child(k.text(slot.name(), 19., WHITE));
    }
    for (i, &dye) in Dye::ALL.iter().skip(usize::from(shop)).enumerate() {
        let y = top + 43. + i as f32 * 60.;
        sample(p, 34., y + 11., 38., dye.color());
        p.spawn(k.label(86., y + 10., dye.name(), 19., WHITE));
        let price = Item(Slot::Lamp, dye).price();
        if price == 0 {
            p.spawn(k.label(164., y + 12., "自带", 17., ICE));
        } else {
            p.spawn(k.label(164., y + 12., format!("{price} 券"), 17., ICE));
        }
        for slot in Slot::ALL {
            let x = 242. + slot as usize as f32 * 134.;
            let item = Item(slot, dye);
            let owned = c.book.owns(item);
            let worn = c.book.gear.at(slot) == Some(dye);
            let preview = shop && c.preview == item;
            let label = if worn {
                "佩戴中"
            } else if owned {
                if shop { "已拥有" } else { "戴上" }
            } else if preview {
                "试戴中"
            } else {
                "试戴"
            };
            let action = if shop || !owned {
                Choose::Preview(item)
            } else {
                Choose::Wear(slot, Some(dye))
            };
            p.spawn(k.tab(
                rect(x, y, 126., 46.),
                Menu::Career(action),
                label,
                if shop { preview } else { worn },
            ));
        }
    }
}

fn gear(p: &mut ChildSpawnerCommands, k: &Kit, c: &Career) {
    fabrics(p, k, c, false);
    for slot in Slot::ALL {
        let x = 242. + slot as usize as f32 * 134.;
        let empty = c.book.gear.at(slot).is_none();
        p.spawn(k.tab(
            rect(x, 441., 126., 46.),
            Menu::Career(Choose::Wear(slot, None)),
            if empty { "未佩戴" } else { "卸下" },
            empty,
        ));
    }
    p.spawn(k.label(34., 535., "纯装饰，仅自己可见", 18., ICE));
    p.spawn(k.button(
        rect(344., 520., 158., 56.),
        open(Section::Store),
        "补给站",
        true,
    ));
}

fn description(gear: Gear) -> String {
    let name = |slot| gear.at(slot).map_or("无", Dye::name);
    format!(
        "头灯  {}      围巾  {}",
        name(Slot::Lamp),
        name(Slot::Scarf)
    )
}

fn sets(p: &mut ChildSpawnerCommands, k: &Kit, c: &Career, prefs: &Settings) {
    for (i, &set) in c.book.sets.iter().enumerate() {
        let y = 171. + i as f32 * 111.;
        let name = ["搭配一", "搭配二", "搭配三"][i];
        if let Some(set) = set {
            sample(p, 34., y + 4., 38., swatch(set.suit));
            p.spawn(k.heading(86., y, format!("{name}   {}", SUITS[set.suit]), 22., WHITE));
            p.spawn(k.label(34., y + 42., description(set.gear), 17., ICE));
            if prefs.suit == set.suit && c.book.gear == set.gear {
                p.spawn(k.label(417., y + 18., "使用中", 18., MINT));
            } else {
                p.spawn(k.tab(
                    rect(288., y + 10., 96., 48.),
                    Menu::Career(Choose::Save(i)),
                    "覆盖",
                    false,
                ));
                button(
                    p,
                    k,
                    rect(392., y + 10., 110., 48.),
                    Choose::Load(i),
                    "换上",
                    false,
                );
            }
        } else {
            p.spawn(k.heading(34., y + 14., name, 22., ICE));
            button(
                p,
                k,
                rect(322., y + 10., 180., 48.),
                Choose::Save(i),
                "保存当前",
                false,
            );
        }
    }
    p.spawn(k.heading(
        34.,
        514.,
        format!("当前   {}", SUITS[prefs.suit]),
        22.,
        WHITE,
    ));
    p.spawn(k.label(34., 558., description(c.book.gear), 17., ICE));
}

fn product(item: Item) -> String {
    format!("{}{}", item.1.name(), item.0.name())
}

fn store(p: &mut ChildSpawnerCommands, k: &Kit, c: &Career) {
    let item = c.preview;
    p.spawn(k.heading(32., 22., "补给站", 36., WHITE));
    p.spawn(k.tab(
        rect(244., 26., 118., 46.),
        open(Section::Rewards),
        "勋章簿",
        false,
    ));
    p.spawn(k.tab(
        rect(370., 26., 132., 46.),
        open(Section::Redeem),
        "新人补给",
        false,
    ));
    fabrics(p, k, c, true);
    p.spawn(k.heading(34., 353., product(item), 29., WHITE));
    let detail = match item.0 {
        Slot::Lamp => "仅自己可见，不照明",
        Slot::Scarf => "仅自己可见，不保暖",
    };
    p.spawn(k.label(34., 405., detail, 17., WHITE));
    p.spawn(k.label(34., 439., "随时可退，全额返券", 17., ICE));

    let credits = c.credits();
    p.spawn(k.label(34., 492., format!("现有 {credits} 券"), 18., WHITE));
    if c.book.owns(item) {
        p.spawn(k.button(
            rect(34., 535., 176., 56.),
            open(Section::Confirm(item, Trade::Return)),
            "退还配饰",
            false,
        ));
        let equipped = c.book.gear.at(item.0) == Some(item.1);
        button(
            p,
            k,
            rect(226., 535., 276., 56.),
            Choose::Wear(item.0, Some(item.1)),
            if equipped { "查看装束" } else { "戴上" },
            true,
        );
    } else if credits >= item.price() {
        p.spawn(k.button(
            rect(34., 535., 468., 56.),
            open(Section::Confirm(item, Trade::Buy)),
            &format!("{} 券兑换并戴上", item.price()),
            true,
        ));
    } else {
        p.spawn(k.label(
            34.,
            549.,
            format!("还差 {} 券", item.price() - credits),
            19.,
            WHITE,
        ));
        let (target, caption) = if c.book.welcomed {
            (Section::Rewards, "勋章奖励")
        } else {
            (Section::Redeem, "新人补给")
        };
        p.spawn(k.button(rect(226., 535., 276., 56.), open(target), caption, true));
    }
}

fn confirm(p: &mut ChildSpawnerCommands, k: &Kit, c: &Career, item: Item, kind: Trade) {
    let credits = c.credits();
    let (title, caption, detail, transaction, balance) = match kind {
        Trade::Buy => (
            "兑换配饰",
            "兑换并戴上",
            "退还时全额返券",
            "花费",
            credits.saturating_sub(item.price()),
        ),
        Trade::Return => (
            "退还配饰",
            "确认退还",
            "同时从当前装束和已保存的搭配中移除",
            "退回",
            credits.saturating_add(item.price()),
        ),
    };
    p.spawn(k.heading(32., 22., title, 36., WHITE));
    sample(p, 34., 118., 84., item.1.color());
    p.spawn(k.heading(147., 124., product(item), 30., WHITE));
    p.spawn(k.label(34., 211., detail, 17., ICE));
    for (i, (name, amount)) in [
        ("现有", credits),
        (transaction, balance.abs_diff(credits)),
        ("结余", balance),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 288. + 66. * i as f32;
        p.spawn(k.label(34., y, name, 19., ICE));
        p.spawn(k.label(212., y - 3., format!("{amount} 券"), 22., WHITE));
    }
    p.spawn(k.button(
        rect(34., 535., 158., 56.),
        open(Section::Store),
        "取消",
        false,
    ));
    button(
        p,
        k,
        rect(208., 535., 294., 56.),
        Choose::Trade(item, kind),
        caption,
        true,
    );
}

fn profile(ui: &mut ChildSpawnerCommands, k: &Kit, c: &Career, prefs: &Settings) {
    let stats = &c.book.stats;
    ui.spawn(k.plate(rect(56., 106., 1168., 620.)))
        .with_children(|p| {
            p.spawn(k.art(rect(32., 32., 410., 205.), 5));
            p.spawn(k.heading(34., 264., c.title(), 34., WHITE));
            p.spawn(k.label(362., 279., "本机档案", 17., ICE));
            sample(p, 34., 347., 52., swatch(prefs.suit));
            p.spawn(k.heading(110., 346., SUITS[prefs.suit], 23., WHITE));
            p.spawn(k.label(110., 390., description(c.book.gear), 17., ICE));
            p.spawn(k.label(
                34.,
                459.,
                format!(
                    "累计在场   {:02}:{:02}",
                    stats.seconds / 60,
                    stats.seconds % 60
                ),
                17.,
                ICE,
            ));
            p.spawn(k.button(
                rect(34., 525., 188., 58.),
                open(Section::Wardrobe),
                "更换装束",
                false,
            ));
            p.spawn(k.button(
                rect(238., 525., 204., 58.),
                open(Section::Rewards),
                "勋章与称号",
                true,
            ));

            p.spawn(k.heading(502., 26., "考察委托", 30., WHITE));
            for (i, order) in stats.commissions().into_iter().enumerate() {
                let y = 91. + 44. * i as f32;
                p.spawn(k.label(504., y, order.task(), 17., WHITE));
                p.spawn(activity::ring(
                    rect(972., y - 3., 31., 31.),
                    4.,
                    f32::from(order.progress) / f32::from(order.goal()),
                    AMBER,
                ));
                p.spawn(k.label(1070., y, format!("+{} 券", order.bonus()), 17., MINT));
            }

            p.spawn(k.heading(502., 245., "上局", 25., WHITE));
            if let Some(last) = stats.last {
                let role = if last.spy { "潜伏者" } else { "考察员" };
                let outcome = if last.won { "胜利" } else { "失利" };
                let end = match last.end {
                    End::Escape(route) => format!("首班：{}", route.name()),
                    End::Down => "考察员全部倒下".into(),
                };
                p.spawn(k.label(504., 300., format!("{role}{outcome}     {end}"), 18., WHITE));
                let record = format!(
                    "行进 {} 米    在场 {:02}:{:02}",
                    last.meters,
                    last.seconds / 60,
                    last.seconds % 60
                );
                let size = text_size(&record, 396., 17.);
                p.spawn(k.label(504., 342., record, size, ICE));
                p.spawn(k.label(932., 299., format!("+{} 券", last.reward()), 18., AMBER));
                if let Some(receipt) = last.receipt {
                    let split = format!("对局 +{}    委托 +{}", receipt.base, receipt.bonus);
                    let size = text_size(&split, 206., 16.);
                    p.spawn(k.label(932., 342., split, size, ICE));
                }
            } else {
                p.spawn(k.label(504., 309., "暂无战绩", 18., ICE));
            }

            p.spawn(k.heading(502., 402., "累计", 25., WHITE));
            p.spawn(k.label(942., 410., "仅统计完成的正式对局", 16., ICE));
            for (i, (caption, value)) in [
                ("完赛", stats.rounds),
                ("胜场", stats.wins),
                ("脱险", stats.escapes),
                ("行进（米）", stats.meters),
                ("开箱", stats.crates),
                ("交付", stats.supplies),
                ("维修", stats.repairs),
                ("救起", stats.rescues),
                ("破坏", stats.breaches),
            ]
            .into_iter()
            .enumerate()
            {
                let x = 504. + 216. * (i % 3) as f32;
                let y = 461. + 46. * (i / 3) as f32;
                p.spawn(k.label(x, y, caption, 17., ICE));
                p.spawn(k.label(x + 90., y, value.to_string(), 17., WHITE));
            }
        });
}

fn rewards(ui: &mut ChildSpawnerCommands, k: &Kit, c: &Career) {
    ui.spawn(k.plate(rect(56., 106., 1168., 620.)))
        .with_children(|p| {
            p.spawn(k.art(rect(32., 32., 410., 205.), 3));
            p.spawn(k.label(34., 268., "当前称号", 17., ICE));
            p.spawn(k.heading(34., 301., c.title(), 32., WHITE));
            if c.book.badge.is_some() {
                button(
                    p,
                    k,
                    rect(324., 300., 118., 48.),
                    Choose::Badge(None),
                    "卸下",
                    false,
                );
            }
            p.spawn(k.label(34., 390., "完赛 40 券，获胜另加 20 券", 18., WHITE));
            p.spawn(k.label(34., 437., "委托另有奖励，训练不发券", 17., ICE));
            p.spawn(k.button(
                rect(34., 525., 188., 58.),
                open(Section::Profile),
                "我的档案",
                false,
            ));

            p.spawn(k.heading(502., 26., "勋章簿", 34., WHITE));
            let mut claimable = false;
            for (i, badge) in Badge::ALL.into_iter().enumerate() {
                let y = 103. + i as f32 * 100.;
                let (task, value, goal, credit) = badge.progress(&c.book.stats);
                let earned = c.book.earned(badge);
                let ready = !earned && value >= goal;
                p.spawn(activity::ring(
                    rect(504., y + 7., 48., 48.),
                    5.,
                    value as f32 / goal as f32,
                    if earned || ready { MINT } else { AMBER },
                ));
                p.spawn(k.heading(572., y, badge.title(), 23., WHITE));
                p.spawn(k.label(572., y + 37., format!("{task}  {goal}"), 17., ICE));
                let reward = if earned {
                    format!("已领 {credit} 券")
                } else {
                    format!("{credit} 券")
                };
                p.spawn(k.label(803., y + 18., reward, 18., if ready { MINT } else { ICE }));
                if c.book.badge == Some(badge) {
                    p.spawn(k.label(1024., y + 18., "佩戴中", 18., MINT));
                } else if earned || ready {
                    button(
                        p,
                        k,
                        rect(962., y + 6., 172., 50.),
                        Choose::Badge(Some(badge)),
                        if earned { "佩戴" } else { "领取并佩戴" },
                        ready && !claimable,
                    );
                    claimable |= ready;
                }
            }
            p.spawn(k.button(
                rect(238., 525., 204., 58.),
                open(Section::Store),
                "去补给站",
                !claimable,
            ));
        });
}

fn redeem(ui: &mut ChildSpawnerCommands, k: &Kit, c: &Career) {
    ui.spawn(k.plate(rect(56., 106., 1168., 620.)))
        .with_children(|p| {
            p.spawn(k.art(rect(32., 32., 548., 426.), 0));
            p.spawn(k.label(34., 506., "领取码", 21., ICE));
            p.spawn(k.heading(132., 492., CODE, 35., WHITE));

            p.spawn(k.heading(660., 83., "新人补给", 36., WHITE));
            p.spawn(k.label(
                662.,
                155.,
                format!("{WELCOME} 张补给券，本机限领一次，可离线领取"),
                19.,
                ICE,
            ));
            if c.book.welcomed {
                p.spawn(k.heading(660., 281., "已领取", 27., MINT));
                p.spawn(k.label(662., 342., format!("现有 {} 券", c.credits()), 20., WHITE));
                p.spawn(k.button(
                    rect(662., 458., 436., 60.),
                    open(Section::Store),
                    "去补给站",
                    true,
                ));
            } else {
                let text = if c.typing() {
                    format!("{}|", c.code)
                } else if c.code.is_empty() {
                    "输入领取码".into()
                } else {
                    c.code.clone()
                };
                button(
                    p,
                    k,
                    rect(662., 267., 436., 60.),
                    Choose::FocusCode,
                    &text,
                    false,
                );
                let (tip, color) = if c.invalid {
                    ("领取码有误，请核对左侧", RED)
                } else if c.typing() {
                    ("回车领取    Esc 结束输入", ICE)
                } else {
                    ("不区分大小写", ICE)
                };
                p.spawn(k.label(662., 347., tip, 17., color));
                button(
                    p,
                    k,
                    rect(662., 458., 178., 60.),
                    Choose::FillCode,
                    "自动填入",
                    false,
                );
                button(
                    p,
                    k,
                    rect(854., 458., 244., 60.),
                    Choose::Redeem,
                    "领取",
                    true,
                );
            }
        });
}
