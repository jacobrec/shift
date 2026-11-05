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
