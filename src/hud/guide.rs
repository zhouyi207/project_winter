use super::*;
use crate::career::{CODE, Section, WELCOME};

struct Lesson {
    title: &'static str,
    image: usize,
    tips: [&'static str; 3],
    keys: [(Key, &'static str); 2],
}

const LESSONS: &[Lesson] = &{
    use Key::*;
    [
        Lesson {
            title: "踏上雪岛",
            image: 5,
            tips: [
                "按住地图键，金框标出你所在的大区。",
                "危急时冲刺，停下来恢复体力。",
                "靠近补给箱，按住互动键或画面里的圆环。",
            ],
            keys: [(Sprint, "冲刺"), (Interact, "互动 / 搜索")],
        },
        Lesson {
            title: "失温与饥饿",
            image: 4,
            tips: [
                "举火照路，也会暴露位置。",
                "回暖屋避寒，或用两份木材生火。",
                "带口粮出门，鱼肉烤熟再吃。",
            ],
            keys: [(UseItem, "食用食物"), (Craft, "制作轮盘")],
        },
        Lesson {
            title: "背包与工具",
            image: 0,
            tips: [
                "伐木用斧，采石用镐。右键装备。",
                "按住互动采集，松开再按拾取。",
                "把整组物品拖出背包即可丢弃。",
            ],
            keys: [(CycleItem, "切换手持"), (DropItem, "丢弃手持")],
        },
        Lesson {
            title: "采集与制作",
            image: 4,
            tips: [
                "捡树枝和碎石，打开制作轮盘。",
                "火把用一份木材，营火用两份。",
                "靠火烹饪，在工作台加工零件。",
            ],
            keys: [(Craft, "制作轮盘"), (Attack, "挥动工具")],
        },
        Lesson {
            title: "地图与标记",
            image: 3,
            tips: [
                "走过的地方会留在地图上。",
                "插旗约定集合点。近处或同频的队友可见。",
                "从「事件」追踪空投，在「任务」切回撤离。",
            ],
            keys: [(Map, "查看地图"), (Mark, "标记位置")],
        },
        Lesson {
            title: "考察员",
            image: 5,
            tips: [
                "三名考察员中有一人脱险就获胜。",
                "分头找材料，分批交付。",
                "留人看守修好的载具，防止破坏。",
            ],
            keys: [(Journal, "野外手册"), (Interact, "交付材料")],
        },
        Lesson {
            title: "潜伏者",
            image: 3,
            tips: [
                "阻止撤离，让所有考察员倒下。",
                "按住破坏键断电，或破坏修好的载具。",
                "避开目击者，留好退路。",
            ],
            keys: [(Sabotage, "破坏设施"), (Attack, "攻击")],
        },
        Lesson {
            title: "电台与通话",
            image: 1,
            tips: [
                "局域网内按住说话，松开即停。",
                "远距离联络要带对讲机。",
                "声音设置里可调语音音量。",
            ],
            keys: [(Talk, "附近语音"), (Transmit, "对讲机通话")],
        },
        Lesson {
            title: "防御与救援",
            image: 0,
            tips: [
                "面向来敌格挡，留意体力。",
                "倒地按互动求救，所有人都能看见位置。",
                "带一份食物，靠近队友按住互动救人。",
            ],
            keys: [(Guard, "格挡"), (Interact, "求救 / 救起同伴")],
        },
        Lesson {
            title: "昼夜与风雪",
            image: 3,
            tips: [
                "天黑前备好火把。",
                "风雪来临前找暖屋。",
                "暴风雪中飞机停航，可换路线。",
            ],
            keys: [(Map, "查看地图"), (Craft, "制作火把")],
        },
        Lesson {
            title: "陆路 · 救援车",
            image: 1,
            tips: [
                "给电站送两块电池，在任务页接线、调频。",
                "给两座塔各装两块电池，回电台发报。",
                "信号送达后去集合点乘车。",
            ],
            keys: [(Journal, "任务进度"), (Interact, "维修 / 登乘")],
        },
        Lesson {
            title: "空路 · 飞机",
            image: 5,
            tips: [
                "用木材和石料修桥，带电池去机场。",
                "按手册要求装马达或加油点烟。",
                "同步两翼控制台，等飞机进场。",
            ],
            keys: [(Journal, "任务进度"), (Map, "查找机场")],
        },
        Lesson {
            title: "水路 · 船只",
            image: 2,
            tips: [
                "带木材和电池去西岸码头。",
                "按手册要求装马达或加油点烟。",
                "等船靠岸。训练免做动力任务。",
            ],
            keys: [(Map, "查找码头"), (Interact, "维修 / 登船")],
        },
        Lesson {
            title: "撤离与观战",
            image: 2,
            tips: [
                "登乘前召集队友，每班可延长一次。",
                "错过班次就等返程或换线。",
                "脱险或遇难后可观战，结算时揭晓身份。",
            ],
            keys: [(Previous, "上一位队员"), (Next, "下一位队员")],
        },
        Lesson {
            title: "联机组队",
            image: 0,
            tips: [
                "在同一可信局域网内建房。",
                "从列表加入，或输入地址、六位房间号。",
                "出发后全员确认身份。",
            ],
            keys: [(Confirm, "菜单确认"), (Back, "菜单返回")],
        },
    ]
};

pub(super) fn show(ui: &mut ChildSpawnerCommands, k: &Kit, desk: &Desk, prefs: &Settings) {
    ui.spawn(k.plate(rect(56., 106., 1168., 620.)))
        .with_children(|p| match desk.panel {
            Panel::Guide => index(p, k, desk.mode == Mode::Solo),
            Panel::Lesson(i) => lesson(p, k, i, prefs),
            Panel::News => dispatch(p, k),
            Panel::Conduct => conduct(p, k),
            _ => unreachable!(),
        });
}

fn index(p: &mut ChildSpawnerCommands, k: &Kit, solo: bool) {
    p.spawn(k.art(rect(30., 32., 426., 213.), 2));
    p.spawn(k.heading(29., 271., "第一班船", 36., WHITE));
    for (i, text) in [
        "带木材和电池去西岸，修船撤离。",
        "三名电脑队友，无潜伏者。",
        "免动力任务，不计战绩和补给券。",
    ]
    .into_iter()
    .enumerate()
    {
        p.spawn(k.label(
            32.,
            336. + 37. * i as f32,
            text,
            18.,
            if i < 2 { WHITE } else { ICE },
        ));
    }
    let (cmd, text) = if solo {
        (Menu::Drill, "开始单人训练")
    } else {
        (Menu::Open(Panel::Room), "返回房间，离开后可训练")
    };
    p.spawn((
        Initial,
        k.button(rect(30., 523., 426., 60.), cmd, text, true),
    ));
    p.spawn(block(490., 32., 1., 554., RULE));
    p.spawn(k.heading(525., 25., "训练指南", 34., WHITE));
    for (i, title) in ["生存基础", "身份与合作", "撤离路线"]
        .into_iter()
        .enumerate()
    {
        p.spawn(k.label(528. + i as f32 * 209., 113., title, 20., AMBER));
    }
    for (i, chapter) in LESSONS.iter().enumerate() {
        p.spawn(k.control(
            rect(
                512. + (i / 5) as f32 * 209.,
                167. + (i % 5) as f32 * 82.,
                195.,
                57.,
            ),
            Menu::Open(Panel::Lesson(i)),
            true,
            Color::NONE,
            TILE,
        ))
        .with_child(k.label(16., 12., chapter.title, 20., WHITE));
    }
}

pub(super) fn turn(index: usize, delta: isize) -> Option<Menu> {
    index
        .checked_add_signed(delta)
        .filter(|&next| next < LESSONS.len())
        .map(|next| Menu::Open(Panel::Lesson(next)))
}

fn lesson(p: &mut ChildSpawnerCommands, k: &Kit, index: usize, prefs: &Settings) {
    let lesson = &LESSONS[index];
    p.spawn(k.heading(33., 22., lesson.title, 36., WHITE));
    p.spawn(k.label(
        932.,
        42.,
        format!("训练指南      {:02} / {:02}", index + 1, LESSONS.len()),
        18.,
        AMBER,
    ));
    p.spawn(block(34., 97., 1100., 1., RULE));
    p.spawn(k.art(rect(34., 137., 432., 216.), lesson.image));
    for (i, (key, label)) in lesson.keys.into_iter().enumerate() {
        let y = 380. + 57. * i as f32;
        p.spawn(tile(middle(rect(34., y, 148., 43.)), TILE, 0.))
            .with_child(k.text(prefs.binding_label(key), 17., AMBER));
        p.spawn(k.label(203., y + 8., label, 18., ICE));
    }
    for (i, tip) in lesson.tips.iter().enumerate() {
        let y = 160. + i as f32 * 110.;
        p.spawn(k.label(506., y, *tip, text_size(tip, 626., 21.), WHITE));
    }
    p.spawn(block(34., 510., 1100., 1., RULE));
    p.spawn(k.button(rect(34., 537., 170., 53.), Menu::Back, "章节目录", false));
    if let Some(previous) = turn(index, -1) {
        p.spawn(k.button(rect(751., 537., 172., 53.), previous, "上一章", false));
    }
    let (cmd, text) = if let Some(next) = turn(index, 1) {
        (next, "下一章")
    } else {
        (Menu::Back, "阅读完毕")
    };
    p.spawn((
        Initial,
        k.button(rect(936., 537., 198., 53.), cmd, text, true),
    ));
}

fn dispatch(p: &mut ChildSpawnerCommands, k: &Kit) {
    p.spawn(k.label(38., 42., "营地快讯    /    01", 19., AMBER));
    p.spawn(k.heading(35., 93., "雪线上的电波", 42., WHITE));
    p.spawn(k.art(rect(38., 201., 573., 286.), 1));
    p.spawn(k.heading(657., 62., "新队员报到", 30., WHITE));
    p.spawn(k.label(
        659.,
        162.,
        format!("凭口令领取 {WELCOME} 张补给券"),
        19.,
        ICE,
    ));
    p.spawn(block(659., 229., 462., 1., RULE));
    p.spawn(k.heading(657., 259., CODE, 44., AMBER));
    p.spawn(k.label(659., 349., "每份档案限领一次，仅用于外观。", 18., ICE));
    p.spawn(k.button(
        rect(659., 520., 462., 60.),
        Menu::Open(Panel::Career(Section::Redeem)),
        "前往兑换",
        true,
    ));
}

fn conduct(p: &mut ChildSpawnerCommands, k: &Kit) {
    p.spawn(k.heading(35., 28., "同行公约", 36., WHITE));
    p.spawn(k.art(rect(36., 128., 478., 239.), 4));
    p.spawn(k.heading(36., 396., "守住最后一堆火", 28., AMBER));
    p.spawn(k.label(38., 461., "对局里可以有秘密，队友间应当有尊重。", 19., ICE));
    for (i, (name, text)) in [
        ("尊重同行者", "不辱骂、不骚扰。需要安静时可关闭语音。"),
        ("公平行动", "不要利用程序漏洞或在观战时泄露他人身份。"),
        (
            "保护个人信息",
            "呼号不是身份验证。只与信任的人分享房间地址。",
        ),
        ("管理通讯录", "在好友页可屏蔽联系人，或从屏蔽名单中移除。"),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 52. + i as f32 * 114.;
        p.spawn(k.heading(573., y, name, 25., WHITE));
        p.spawn(k.label(574., y + 49., text, 18., ICE));
    }
    p.spawn(k.button(
        rect(574., 520., 256., 55.),
        Menu::Settings,
        "声音与设置",
        false,
    ));
    p.spawn(k.button(
        rect(855., 520., 268., 55.),
        Menu::Open(Panel::Radio(crate::radio::Section::Friends)),
        "好友管理",
        true,
    ));
}
