use crate::model::{Entity, Trigger};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Edge {
    Left,
    Right,
    Bottom,
    Top,
}

pub fn exit_edge(room_w: i32, room_h: i32, exit: &Entity) -> Option<Edge> {
    let Entity::Exit { x, y, w, h, .. } = *exit else { return None };
    let l = x == 0;
    let r = x + w == room_w;
    let b = y == 0;
    let t = y + h == room_h;
    let order = if h > w {
        [(l, Edge::Left), (r, Edge::Right), (b, Edge::Bottom), (t, Edge::Top)]
    } else {
        [(b, Edge::Bottom), (t, Edge::Top), (l, Edge::Left), (r, Edge::Right)]
    };
    order.into_iter().find(|(m, _)| *m).map(|(_, e)| e)
}

pub fn along_edge_len(edge: Edge, exit: &Entity) -> i32 {
    let (w, h) = exit.size();
    match edge {
        Edge::Left | Edge::Right => h,
        Edge::Bottom | Edge::Top => w,
    }
}

pub fn arrival_rect(room_w: i32, room_h: i32, exit: &Entity) -> (i32, i32, i32, i32) {
    let (x, y) = exit.pos();
    let trigger = match exit {
        Entity::Exit { trigger, .. } => *trigger,
        _ => Trigger::Door,
    };
    if trigger == Trigger::Door {
        return (x, y, 2, 2);
    }
    match exit_edge(room_w, room_h, exit) {
        Some(Edge::Left) => (1, y, 2, 2),
        Some(Edge::Right) => (room_w - 3, y, 2, 2),
        Some(Edge::Bottom) => (x, 1, 2, 2),
        Some(Edge::Top) => (x, room_h - 3, 2, 2),
        None => (x, y, 2, 2),
    }
}

pub fn ground_offsets(rooms: &std::collections::BTreeMap<String, crate::model::Room>) -> std::collections::BTreeMap<String, i32> {
    use crate::model::Season;
    use std::collections::{BTreeMap, VecDeque};

    let mut links: BTreeMap<&str, Vec<(&str, i32)>> = BTreeMap::new();
    for (aid, a) in rooms {
        for season in Season::ALL {
            for e in a.entities.get(season) {
                let Entity::Exit { trigger: Trigger::Edge, y, to_room, to_exit, .. } = e else { continue };
                let Some(b) = rooms.get(to_room) else { continue };
                let Some(edge) = exit_edge(a.width, a.height, e) else { continue };
                let target = Season::ALL.iter().find_map(|s| {
                    b.entities.get(*s).iter().find(|t| matches!(t, Entity::Exit { trigger: Trigger::Edge, .. }) && t.id() == to_exit)
                });
                let delta = match edge {
                    Edge::Left | Edge::Right => {
                        let Some(t) = target else { continue };
                        y - t.pos().1
                    }
                    Edge::Bottom => -b.height,
                    Edge::Top => a.height,
                };
                links.entry(aid).or_default().push((to_room, delta));
                links.entry(to_room).or_default().push((aid, -delta));
            }
        }
    }

    let mut out: BTreeMap<String, i32> = BTreeMap::new();
    for seed in rooms.keys() {
        if out.contains_key(seed) {
            continue;
        }
        let mut component: BTreeMap<&str, i32> = BTreeMap::new();
        component.insert(seed, 0);
        let mut queue = VecDeque::from([seed.as_str()]);
        while let Some(a) = queue.pop_front() {
            let oa = component[a];
            for (b, d) in links.get(a).into_iter().flatten() {
                if !component.contains_key(b) {
                    component.insert(b, oa + d);
                    queue.push_back(b);
                }
            }
        }
        let lowest = component.values().copied().min().unwrap_or(0);
        for (room, o) in component {
            out.insert(room.to_owned(), o - lowest);
        }
    }
    out
}
