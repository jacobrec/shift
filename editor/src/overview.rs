use super::actions::ActionId;
use super::ui::{self, rect, text, TEXT};
use super::*;
use game::render::{draw_resolved_px, RoomRenderCache};
use level_format::{exit_edge, Edge, Entity, LevelData, Room, TileLayer};
use std::collections::{BTreeMap, HashMap, VecDeque};

pub const AREA: Rectangle = Rectangle { x: 0.0, y: 40.0, width: 1600.0, height: 836.0 };
const TOOLBAR: Rectangle = Rectangle { x: 8.0, y: 48.0, width: 900.0, height: 30.0 };
const DOUBLE_CLICK: f64 = 0.4;

const ROW_GAP: f32 = 6.0;

#[derive(Clone, Debug, PartialEq)]
struct Node {
    pub id: String,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Debug, PartialEq)]
struct AlignLink {
    pub a: String,
    pub a_edge: Option<Edge>,
    pub a_c: (f32, f32),
    pub b: String,
    pub b_c: (f32, f32),
}

fn bounds(nodes: &[Node], pos: &BTreeMap<String, (f32, f32)>) -> Option<(f32, f32, f32, f32)> {
    let mut b: Option<(f32, f32, f32, f32)> = None;
    for n in nodes {
        let Some(&(x, y)) = pos.get(&n.id) else { continue };
        b = Some(match b {
            None => (x, y, x + n.w, y + n.h),
            Some((a, bb, c, d)) => (a.min(x), bb.min(y), c.max(x + n.w), d.max(y + n.h)),
        });
    }
    b
}

fn place_next_to(parent: &Node, pp: (f32, f32), child: &Node, edge: Option<Edge>, a_c: (f32, f32), b_c: (f32, f32)) -> (f32, f32) {
    let ay = pp.1 + parent.h - a_c.1;
    let by_off = child.h - b_c.1;
    match edge {
        Some(Edge::Right) => (pp.0 + parent.w, ay - by_off),
        Some(Edge::Left) => (pp.0 - child.w, ay - by_off),
        Some(Edge::Top) => (pp.0 + a_c.0 - b_c.0, pp.1 - child.h),
        Some(Edge::Bottom) => (pp.0 + a_c.0 - b_c.0, pp.1 + parent.h),
        None => (pp.0, pp.1 + parent.h + 4.0),
    }
}

fn aligned_layout(nodes: &[Node], links: &[AlignLink], start: &str) -> BTreeMap<String, (f32, f32)> {
    let by_id: BTreeMap<&str, &Node> = nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let opposite = |e: Edge| match e {
        Edge::Left => Edge::Right,
        Edge::Right => Edge::Left,
        Edge::Top => Edge::Bottom,
        Edge::Bottom => Edge::Top,
    };
    let mut adj: BTreeMap<&str, Vec<(&str, Option<Edge>, (f32, f32), (f32, f32))>> = BTreeMap::new();
    for l in links {
        if by_id.contains_key(l.a.as_str()) && by_id.contains_key(l.b.as_str()) && l.a != l.b {
            adj.entry(l.a.as_str()).or_default().push((l.b.as_str(), l.a_edge, l.a_c, l.b_c));
            adj.entry(l.b.as_str()).or_default().push((l.a.as_str(), l.a_edge.map(opposite), l.b_c, l.a_c));
        }
    }
    let mut pos: BTreeMap<String, (f32, f32)> = BTreeMap::new();
    let mut roots: Vec<&str> = Vec::new();
    if by_id.contains_key(start) {
        roots.push(start);
    }
    roots.extend(nodes.iter().map(|n| n.id.as_str()).filter(|id| *id != start));
    for root in roots {
        if pos.contains_key(root) {
            continue;
        }
        let origin_y = bounds(nodes, &pos).map_or(0.0, |b| b.3 + ROW_GAP);
        pos.insert(root.to_owned(), (0.0, origin_y));
        let mut q = VecDeque::from([root]);
        while let Some(id) = q.pop_front() {
            let parent = by_id[id];
            let pp = pos[id];
            for (other, edge, a_c, b_c) in adj.get(id).cloned().unwrap_or_default() {
                if pos.contains_key(other) {
                    continue;
                }
                let p = place_next_to(parent, pp, by_id[other], edge, a_c, b_c);
                pos.insert(other.to_owned(), p);
                q.push_back(other);
            }
        }
    }
    pos
}

pub fn allows(id: ActionId) -> bool {
    matches!(
        id,
        ActionId::Overview
            | ActionId::Cancel
            | ActionId::Help
            | ActionId::Save
            | ActionId::Undo
            | ActionId::Redo
            | ActionId::SeasonToggle
            | ActionId::Play
            | ActionId::RoomPicker
            | ActionId::NewRoom
            | ActionId::FitRoom
    )
}

#[derive(Clone, Debug)]
enum OvDrag {
    Pan,
}

pub struct OverviewState {
    pub zoom: f32,
    pub cx: f32,
    pub cy: f32,
    drag: Option<OvDrag>,
    last_click: Option<(String, f64)>,
    hover: Option<String>,
    thumbs: HashMap<String, (u64, Season, RoomRenderCache)>,
}

impl Default for OverviewState {
    fn default() -> Self {
        OverviewState { zoom: 4.0, cx: 0.0, cy: 0.0, drag: None, last_click: None, hover: None, thumbs: HashMap::new() }
    }
}

fn nodes_of(data: &LevelData) -> Vec<Node> {
    data.rooms.iter().map(|(id, r)| Node { id: id.clone(), w: r.width as f32, h: r.height as f32 }).collect()
}

fn start_of(data: &LevelData) -> String {
    if data.rooms.contains_key(&data.level.start_room) {
        data.level.start_room.clone()
    } else {
        data.rooms.keys().next().cloned().unwrap_or_default()
    }
}

pub fn positions(data: &LevelData) -> BTreeMap<String, (f32, f32)> {
    let mut links: Vec<AlignLink> = Vec::new();
    for (id, room) in &data.rooms {
        for e in ops::all_entities(room) {
            let Entity::Exit { to_room, to_exit, .. } = e else { continue };
            let Some(target) = data.rooms.get(to_room) else { continue };
            let Some(t) = ops::all_entities(target).find(|t| t.is_exit() && t.id() == to_exit) else { continue };
            let c = |e: &Entity| {
                let (x, y, w, h) = e.rect();
                (x as f32 + w as f32 / 2.0, y as f32 + h as f32 / 2.0)
            };
            links.push(AlignLink {
                a: id.clone(),
                a_edge: exit_edge(room.width, room.height, e),
                a_c: c(e),
                b: to_room.clone(),
                b_c: c(t),
            });
        }
    }
    aligned_layout(&nodes_of(data), &links, &start_of(data))
}

fn exit_center(room: &Room, pos: (f32, f32), e: &Entity) -> (f32, f32) {
    let (x, y, w, h) = e.rect();
    (pos.0 + x as f32 + w as f32 / 2.0, pos.1 + room.height as f32 - (y as f32 + h as f32 / 2.0))
}

impl Editor {
    pub fn toggle_overview(&mut self, env: &mut Env) {
        self.finish_pending(env);
        self.ov_open = !self.ov_open;
        if self.ov_open {
            self.pasting = false;
            self.ui.blur();
            self.ov.drag = None;
            self.ov_fit(env);
        }
    }

    pub fn ov_fit(&mut self, env: &Env) {
        let pos = positions(&env.ws.level);
        let nodes = nodes_of(&env.ws.level);
        let Some((x0, y0, x1, y1)) = bounds(&nodes, &pos) else { return };
        let (bw, bh) = ((x1 - x0).max(1.0), (y1 - y0).max(1.0));
        self.ov.zoom = ((AREA.width - 120.0) / bw).min((AREA.height - 160.0) / bh).clamp(0.5, 24.0);
        self.ov.cx = (x0 + x1) / 2.0;
        self.ov.cy = (y0 + y1) / 2.0;
    }

    fn ov_to_screen(&self, p: (f32, f32)) -> (f32, f32) {
        (AREA.x + AREA.width / 2.0 + (p.0 - self.ov.cx) * self.ov.zoom, AREA.y + AREA.height / 2.0 + (p.1 - self.ov.cy) * self.ov.zoom)
    }

    fn ov_to_world(&self, s: Vector2) -> (f32, f32) {
        (self.ov.cx + (s.x - AREA.x - AREA.width / 2.0) / self.ov.zoom, self.ov.cy + (s.y - AREA.y - AREA.height / 2.0) / self.ov.zoom)
    }

    fn ov_hit(&self, env: &Env, pos: &BTreeMap<String, (f32, f32)>, m: Vector2) -> Option<String> {
        let w = self.ov_to_world(m);
        env.ws
            .level
            .rooms
            .iter()
            .rev()
            .find(|(id, r)| pos.get(*id).is_some_and(|p| w.0 >= p.0 && w.0 < p.0 + r.width as f32 && w.1 >= p.1 && w.1 < p.1 + r.height as f32))
            .map(|(id, _)| id.clone())
    }

    pub(super) fn overview_input(&mut self, env: &mut Env) {
        let inp = self.ui.inp.clone();
        let over = self.ui.active() && ui::contains(AREA, inp.mouse) && !ui::contains(TOOLBAR, inp.mouse);
        let pos = positions(&env.ws.level);
        self.ov.hover = if over { self.ov_hit(env, &pos, inp.mouse) } else { None };
        match self.ov.drag.clone() {
            Some(OvDrag::Pan) => {
                if inp.l_down || inp.m_down {
                    self.ov.cx -= inp.delta.x / self.ov.zoom;
                    self.ov.cy -= inp.delta.y / self.ov.zoom;
                } else {
                    self.ov.drag = None;
                }
                return;
            }
            None => {}
        }
        if !over {
            return;
        }
        if inp.wheel != 0.0 {
            let before = self.ov_to_world(inp.mouse);
            self.ov.zoom = (self.ov.zoom * if inp.wheel > 0.0 { 1.2 } else { 1.0 / 1.2 }).clamp(0.4, 40.0);
            let after = self.ov_to_world(inp.mouse);
            self.ov.cx += before.0 - after.0;
            self.ov.cy += before.1 - after.1;
        }
        if inp.m_press || (inp.l_press && inp.space_down) {
            self.ov.drag = Some(OvDrag::Pan);
            return;
        }
        if inp.l_press {
            match self.ov.hover.clone() {
                Some(id) => {
                    let double = self.ov.last_click.as_ref().is_some_and(|(last, t)| *last == id && inp.time - t < DOUBLE_CLICK);
                    if double {
                        self.ov.last_click = None;
                        self.goto_room(env, &id, None);
                        return;
                    }
                    self.ov.last_click = Some((id, inp.time));
                    self.ov.drag = Some(OvDrag::Pan);
                }
                None => self.ov.drag = Some(OvDrag::Pan),
            }
        }
    }

    pub(super) fn draw_overview(&mut self, d: &mut RaylibDrawHandle, env: &mut Env) {
        d.draw_rectangle_rec(AREA, Color::new(38, 40, 48, 255));
        let pos = positions(&env.ws.level);
        let season = self.season;
        let version = self.version;
        let sky = ui::sky(season);
        let z = self.ov.zoom;
        ui::clip(AREA);
        let ids: Vec<String> = env.ws.level.rooms.keys().cloned().collect();
        let start = env.ws.level.level.start_room.clone();
        for id in &ids {
            let Some(room) = env.ws.level.rooms.get(id) else { continue };
            let Some(&p) = pos.get(id) else { continue };
            let (sx, sy) = self.ov_to_screen(p);
            let (w, h) = (room.width as f32 * z, room.height as f32 * z);
            if sx > AREA.x + AREA.width || sy > AREA.y + AREA.height || sx + w < AREA.x || sy + h < AREA.y {
                continue;
            }
            d.draw_rectangle_rec(rect(sx, sy, w, h), sky);
            let stale = self.ov.thumbs.get(id).is_none_or(|(v, s, c)| *v != version || *s != season || c.width() != room.width || c.height() != room.height);
            if stale {
                let cache = RoomRenderCache::build(room, season, env.textures, &env.ws.overrides);
                self.ov.thumbs.insert(id.clone(), (version, season, cache));
            }
            if let Some((_, _, cache)) = self.ov.thumbs.get(id) {
                let (vx0, vx1) = (((AREA.x - sx) / z).floor().max(0.0) as i32, (((AREA.x + AREA.width - sx) / z).ceil() as i32).min(room.width));
                let (vy0, vy1) = (((AREA.y - sy) / z).floor().max(0.0) as i32, (((AREA.y + AREA.height - sy) / z).ceil() as i32).min(room.height));
                for wy in vy0..vy1 {
                    let ry = room.height - 1 - wy;
                    for wx in vx0..vx1 {
                        let Some(tile) = cache.get(TileLayer::Midground, wx, ry) else { continue };
                        let (tx, ty) = (sx + wx as f32 * z, sy + wy as f32 * z);
                        if z < 3.0 {
                            d.draw_rectangle_rec(rect(tx, ty, z.max(1.0), z.max(1.0)), Color::new(70, 66, 74, 255));
                        } else {
                            draw_resolved_px(d, env.textures, tile, tx, ty, z, Color::WHITE);
                        }
                    }
                }
            }
            let current = *id == self.room_id;
            let hover = self.ov.hover.as_deref() == Some(id.as_str());
            let (border, thick) = if hover {
                (Color::WHITE, 3.0)
            } else if current {
                (Color::new(80, 140, 235, 255), 3.0)
            } else if *id == start {
                (Color::new(240, 190, 40, 255), 3.0)
            } else {
                (Color::new(20, 20, 28, 255), 2.0)
            };
            d.draw_rectangle_lines_ex(rect(sx, sy, w, h), thick, border);
            let mut label = format!("{id}  {}x{}", room.width, room.height);
            if *id == start {
                label += "  (start)";
            }
            let lw = ui::text_width(&label, ui::FONT) as f32 + 8.0;
            d.draw_rectangle(sx as i32, (sy - 17.0) as i32, lw as i32, 16, Color::new(0, 0, 0, 170));
            text(d, &label, sx + 4.0, sy - 14.0, Color::WHITE);
        }
        self.draw_overview_edges(d, env, &pos);
        ui::unclip();

        d.draw_rectangle_rec(TOOLBAR, Color::new(236, 236, 236, 235));
        text(d, "Rooms are aligned by their linked exits   Drag: pan   Double-click: open   Wheel: zoom   M / Esc: back", 16.0, 58.0, TEXT);
        let ly = AREA.y + AREA.height - 24.0;
        d.draw_rectangle(8, ly as i32 - 4, 520, 22, Color::new(236, 236, 236, 235));
        d.draw_line_ex(Vector2::new(14.0, ly + 7.0), Vector2::new(44.0, ly + 7.0), 2.0, LINK_OK);
        text(d, "linked", 50.0, ly + 1.0, TEXT);
        arrow(d, (110.0, ly + 7.0), (140.0, ly + 7.0), LINK_ONE_WAY);
        text(d, "one-way", 148.0, ly + 1.0, TEXT);
        d.draw_line_ex(Vector2::new(220.0, ly + 7.0), Vector2::new(250.0, ly + 7.0), 2.0, LINK_BROKEN);
        text(d, "broken / unset", 258.0, ly + 1.0, TEXT);
        text(d, &format!("{} room(s)", ids.len()), 380.0, ly + 1.0, TEXT);
    }

    fn draw_overview_edges(&self, d: &mut RaylibDrawHandle, env: &Env, pos: &BTreeMap<String, (f32, f32)>) {
        let data = &env.ws.level;
        for (id, room) in &data.rooms {
            let Some(&p) = pos.get(id) else { continue };
            for e in room.entities.get(self.season) {
                let Entity::Exit { id: eid, to_room, to_exit, .. } = e else { continue };
                let a = exit_center(room, p, e);
                let sa = self.ov_to_screen(a);
                d.draw_circle(sa.0 as i32, sa.1 as i32, 3.0, Color::new(20, 20, 28, 255));
                let target = data.rooms.get(to_room);
                let target_exit = target.and_then(|t| t.entities.get(self.season).iter().find(|x| x.is_exit() && x.id() == to_exit));
                match (target, target_exit) {
                    (Some(t), Some(te)) => {
                        let tp = pos.get(to_room).copied().unwrap_or((0.0, 0.0));
                        let b = exit_center(t, tp, te);
                        let back = matches!(te, Entity::Exit { to_room: br, to_exit: be, .. } if br == id && be == eid);
                        if back && (id.as_str(), eid.as_str()) > (to_room.as_str(), to_exit.as_str()) {
                            continue;
                        }
                        let (sa, sb) = (self.ov_to_screen(a), self.ov_to_screen(b));
                        if back {
                            line(d, sa, sb, LINK_OK);
                        } else {
                            arrow(d, sa, sb, LINK_ONE_WAY);
                        }
                        d.draw_circle(sb.0 as i32, sb.1 as i32, 3.0, Color::new(20, 20, 28, 255));
                    }
                    (Some(t), None) => {
                        let tp = pos.get(to_room).copied().unwrap_or((0.0, 0.0));
                        let b = (tp.0 + t.width as f32 / 2.0, tp.1 + t.height as f32 / 2.0);
                        arrow(d, sa, self.ov_to_screen(b), LINK_BROKEN);
                    }
                    (None, _) => {
                        let (rw, rh) = (room.width as f32, room.height as f32);
                        let rel = (a.0 - p.0, a.1 - p.1);
                        let dir = [(rel.0, (-1.0, 0.0)), (rw - rel.0, (1.0, 0.0)), (rel.1, (0.0, -1.0)), (rh - rel.1, (0.0, 1.0))]
                            .into_iter()
                            .min_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal))
                            .map_or((1.0, 0.0), |x| x.1);
                        let end = (sa.0 + dir.0 * 34.0, sa.1 + dir.1 * 34.0);
                        line(d, sa, end, LINK_BROKEN);
                        d.draw_circle(end.0 as i32, end.1 as i32, 8.0, LINK_BROKEN);
                        text(d, "?", end.0 - 3.0, end.1 - 6.0, Color::WHITE);
                    }
                }
            }
        }
    }
}

const LINK_OK: Color = Color::new(20, 70, 140, 255);
const LINK_ONE_WAY: Color = Color::new(210, 120, 0, 255);
const LINK_BROKEN: Color = Color::new(225, 30, 30, 255);

fn line(d: &mut RaylibDrawHandle, a: (f32, f32), b: (f32, f32), c: Color) {
    d.draw_line_ex(Vector2::new(a.0, a.1), Vector2::new(b.0, b.1), 4.0, Color::new(255, 255, 255, 200));
    d.draw_line_ex(Vector2::new(a.0, a.1), Vector2::new(b.0, b.1), 2.0, c);
}

fn arrow(d: &mut RaylibDrawHandle, a: (f32, f32), b: (f32, f32), c: Color) {
    line(d, a, b, c);
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = (dx * dx + dy * dy).sqrt().max(0.001);
    let (ux, uy) = (dx / len, dy / len);
    let size = 12.0;
    let base = (b.0 - ux * size, b.1 - uy * size);
    let (px, py) = (-uy * size * 0.5, ux * size * 0.5);
    d.draw_triangle(Vector2::new(b.0, b.1), Vector2::new(base.0 + px, base.1 + py), Vector2::new(base.0 - px, base.1 - py), c);
    d.draw_triangle(Vector2::new(b.0, b.1), Vector2::new(base.0 - px, base.1 - py), Vector2::new(base.0 + px, base.1 + py), c);
}
