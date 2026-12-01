use level_format::{arrival_rect, Cell, Entity, Layered, LevelData, Room, Season, TileLayer, Trigger};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LayerSel {
    Tile(TileLayer),
    Entities,
}

impl LayerSel {
    pub const ALL: [LayerSel; 5] = [
        LayerSel::Tile(TileLayer::Background),
        LayerSel::Tile(TileLayer::Midground),
        LayerSel::Tile(TileLayer::Decoration),
        LayerSel::Tile(TileLayer::Foreground),
        LayerSel::Entities,
    ];
    pub fn index(self) -> usize {
        match self {
            LayerSel::Tile(l) => l.index(),
            LayerSel::Entities => 4,
        }
    }
    pub fn from_index(i: usize) -> LayerSel {
        Self::ALL[i.min(4)]
    }
    pub fn label(self) -> &'static str {
        match self {
            LayerSel::Tile(TileLayer::Background) => "Background",
            LayerSel::Tile(TileLayer::Midground) => "Midground",
            LayerSel::Tile(TileLayer::Decoration) => "Decoration",
            LayerSel::Tile(TileLayer::Foreground) => "Foreground",
            LayerSel::Entities => "Entities",
        }
    }
    pub fn tile(self) -> Option<TileLayer> {
        match self {
            LayerSel::Tile(l) => Some(l),
            LayerSel::Entities => None,
        }
    }
}

pub fn layer_is_shared(room: &Room, sel: LayerSel) -> bool {
    match sel {
        LayerSel::Tile(l) => room.layer(l).is_shared(),
        LayerSel::Entities => room.entities.is_shared(),
    }
}

pub fn brush_cells(cx: i32, cy: i32, size: i32) -> Vec<(i32, i32)> {
    let size = size.max(1);
    let o = (size - 1) / 2;
    let mut v = Vec::with_capacity((size * size) as usize);
    for y in 0..size {
        for x in 0..size {
            v.push((cx - o + x, cy - o + y));
        }
    }
    v
}

pub fn line_cells(x0: i32, y0: i32, x1: i32, y1: i32) -> Vec<(i32, i32)> {
    let (mut x, mut y) = (x0, y0);
    let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
    let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
    let mut err = dx + dy;
    let mut out = vec![(x, y)];
    while (x, y) != (x1, y1) {
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
        out.push((x, y));
    }
    out
}

pub fn paint(
    room: &mut Room,
    layer: TileLayer,
    season: Season,
    cells: &[(i32, i32)],
    cell: Option<&Cell>,
) -> Option<(i32, i32, i32, i32)> {
    let grid = room.layer_mut(layer).get_mut(season);
    let mut bounds: Option<(i32, i32, i32, i32)> = None;
    for &(x, y) in cells {
        if !grid.in_bounds(x, y) || grid.get(x, y) == cell {
            continue;
        }
        grid.set(x, y, cell.cloned());
        bounds = Some(match bounds {
            None => (x, y, x, y),
            Some((a, b, c, d)) => (a.min(x), b.min(y), c.max(x), d.max(y)),
        });
    }
    bounds
}

pub fn cell_at(room: &Room, layer: TileLayer, season: Season, x: i32, y: i32) -> Option<&Cell> {
    room.layer(layer).get(season).get(x, y)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EntityKind {
    Spawn,
    Carrot,
    Bowtie,
    DoubleJumpBowtie,
    Jumpshroom,
    EdgeExit,
    DoorExit,
    Decoration,
    Bounceshroom,
    Hideshroom,
    Birds,
    Frogs,
    Smoke,
    Cloud,
    Chair,
    Bed,
    Tv,
    PicnicBasket,
    Lady,
}

pub const DEFAULT_CLOUD_INTERVAL: f32 = 3.0;
pub const DEFAULT_CLOUD_SPEED: f32 = 4.0;
pub const DECORATION_PREFIX: &str = "tiles/decorations/";

pub fn decoration_images() -> Vec<&'static str> {
    game::SINGLE_TILES.iter().copied().filter(|id| id.starts_with(DECORATION_PREFIX)).collect()
}

impl EntityKind {
    pub const ALL: [EntityKind; 18] = [
        EntityKind::Spawn,
        EntityKind::Carrot,
        EntityKind::Bowtie,
        EntityKind::DoubleJumpBowtie,
        EntityKind::Jumpshroom,
        EntityKind::Bounceshroom,
        EntityKind::Hideshroom,
        EntityKind::Birds,
        EntityKind::Frogs,
        EntityKind::Smoke,
        EntityKind::Cloud,
        EntityKind::Chair,
        EntityKind::Bed,
        EntityKind::Tv,
        EntityKind::PicnicBasket,
        EntityKind::Lady,
        EntityKind::EdgeExit,
        EntityKind::DoorExit,
    ];
    pub fn label(self) -> &'static str {
        match self {
            EntityKind::Spawn => "Test spawn",
            EntityKind::Carrot => "Carrot",
            EntityKind::Bowtie => "Bowtie",
            EntityKind::DoubleJumpBowtie => "Double jump bowtie",
            EntityKind::Jumpshroom => "Jumpshroom",
            EntityKind::EdgeExit => "Edge exit",
            EntityKind::DoorExit => "Door exit",
            EntityKind::Decoration => "Decoration",
            EntityKind::Bounceshroom => "Bounceshroom",
            EntityKind::Hideshroom => "Hideshroom",
            EntityKind::Birds => "Birds",
            EntityKind::Frogs => "Frogs",
            EntityKind::Smoke => "Smoke",
            EntityKind::Cloud => "Cloud",
            EntityKind::Chair => "Chair",
            EntityKind::Bed => "Bed",
            EntityKind::Tv => "TV",
            EntityKind::PicnicBasket => "Picnic basket",
            EntityKind::Lady => "Lady",
        }
    }
    pub fn id_prefix(self) -> &'static str {
        match self {
            EntityKind::Spawn => "spawn",
            EntityKind::Carrot => "carrot",
            EntityKind::Bowtie => "bowtie",
            EntityKind::DoubleJumpBowtie => "double_jump_bowtie",
            EntityKind::Jumpshroom => "jumpshroom",
            EntityKind::EdgeExit => "exit",
            EntityKind::DoorExit => "door",
            EntityKind::Decoration => "decoration",
            EntityKind::Bounceshroom => "bounceshroom",
            EntityKind::Hideshroom => "hideshroom",
            EntityKind::Birds => "birds",
            EntityKind::Frogs => "frogs",
            EntityKind::Smoke => "smoke",
            EntityKind::Cloud => "cloud",
            EntityKind::Chair => "chair",
            EntityKind::Bed => "bed",
            EntityKind::Tv => "tv",
            EntityKind::PicnicBasket => "picnic_basket",
            EntityKind::Lady => "lady",
        }
    }
    pub fn is_shroom(self) -> bool {
        matches!(self, EntityKind::Bounceshroom | EntityKind::Hideshroom)
    }
    pub fn rotates(self) -> bool {
        self.is_shroom() || self == EntityKind::Cloud
    }
    pub fn is_exit(self) -> bool {
        matches!(self, EntityKind::EdgeExit | EntityKind::DoorExit)
    }
}

pub fn entity_type_name(e: &Entity) -> &'static str {
    match e {
        Entity::Spawn { .. } => "Spawn",
        Entity::Carrot { .. } => "Carrot",
        Entity::Bowtie { .. } => "Bowtie",
        Entity::DoubleJumpBowtie { .. } => "Double jump bowtie",
        Entity::Jumpshroom { .. } => "Jumpshroom",
        Entity::Decoration { .. } => "Decoration",
        Entity::Bounceshroom { .. } => "Bounceshroom",
        Entity::Hideshroom { .. } => "Hideshroom",
        Entity::Birds { .. } => "Birds",
        Entity::Frogs { .. } => "Frogs",
        Entity::Smoke { .. } => "Smoke",
        Entity::Cloud { .. } => "Cloud",
        Entity::Chair { .. } => "Chair",
        Entity::Bed { .. } => "Bed",
        Entity::Tv { .. } => "TV",
        Entity::PicnicBasket { .. } => "Picnic basket",
        Entity::Lady { .. } => "Lady",
        Entity::Exit { trigger: Trigger::Edge, .. } => "Edge exit",
        Entity::Exit { trigger: Trigger::Door, .. } => "Door exit",
    }
}

pub fn all_entities(room: &Room) -> impl Iterator<Item = &Entity> {
    let (first, second) = match &room.entities {
        Layered::Shared(v) => (v, None),
        Layered::PerSeason { summer, winter } => (summer, Some(winter)),
    };
    first.iter().chain(second.into_iter().flatten())
}

pub fn exits_to<'a>(room: &'a Room, target: &'a str) -> impl Iterator<Item = &'a Entity> {
    all_entities(room).filter(move |e| matches!(e, Entity::Exit { to_room, .. } if to_room == target))
}

pub fn unique_id(room: &Room, prefix: &str) -> String {
    (1..)
        .map(|n| format!("{prefix}_{n:02}"))
        .find(|c| all_entities(room).all(|e| e.id() != c))
        .expect("infinite range")
}

pub fn id_taken(room: &Room, season: Season, id: &str, except: Option<usize>) -> bool {
    room.entities.get(season).iter().enumerate().any(|(i, e)| Some(i) != except && e.id() == id)
}

pub fn new_entity(room: &Room, kind: EntityKind, image: &str, rotation: u8, x: i32, y: i32, w: i32, h: i32) -> Entity {
    let id = unique_id(room, kind.id_prefix());
    match kind {
        EntityKind::Spawn => Entity::Spawn { id, x, y },
        EntityKind::Carrot => Entity::Carrot { id, x, y },
        EntityKind::Bowtie => Entity::Bowtie { id, x, y },
        EntityKind::DoubleJumpBowtie => Entity::DoubleJumpBowtie { id, x, y },
        EntityKind::Jumpshroom => Entity::Jumpshroom { id, x, y },
        EntityKind::Birds => Entity::Birds { id, x, y },
        EntityKind::Frogs => Entity::Frogs { id, x, y },
        EntityKind::Smoke => Entity::Smoke { id, x, y },
        EntityKind::Chair => Entity::Chair { id, x, y },
        EntityKind::Bed => Entity::Bed { id, x, y },
        EntityKind::Tv => Entity::Tv { id, x, y },
        EntityKind::PicnicBasket => Entity::PicnicBasket { id, x, y },
        EntityKind::Lady => Entity::Lady { id, x, y },
        EntityKind::Cloud => Entity::Cloud { id, x, y, direction: rotation % 4, interval: DEFAULT_CLOUD_INTERVAL, speed: DEFAULT_CLOUD_SPEED },
        EntityKind::Bounceshroom => Entity::Bounceshroom { id, x, y, rotation: rotation % 4 },
        EntityKind::Hideshroom => Entity::Hideshroom { id, x, y, rotation: rotation % 4 },
        EntityKind::Decoration => Entity::Decoration { id, image: image.to_owned(), x, y, w: w.max(1), h: h.max(1) },
        EntityKind::EdgeExit | EntityKind::DoorExit => Entity::Exit {
            id,
            trigger: if kind == EntityKind::EdgeExit { Trigger::Edge } else { Trigger::Door },
            x,
            y,
            w: w.max(1),
            h: h.max(1),
            to_room: String::new(),
            to_exit: String::new(),
        },
    }
}

pub fn clamp_pos(room: &Room, x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
    (x.clamp(0, (room.width - w).max(0)), y.clamp(0, (room.height - h).max(0)))
}

pub fn place_entity(room: &mut Room, season: Season, e: Entity) -> usize {
    let list = room.entities.get_mut(season);
    list.push(e);
    list.len() - 1
}

pub fn find_entity(room: &Room, season: Season, id: &str) -> Option<usize> {
    room.entities.get(season).iter().position(|e| e.id() == id)
}

pub fn find_entity_any(room: Option<&Room>, id: &str) -> bool {
    room.is_some_and(|r| Season::ALL.iter().any(|s| find_entity(r, *s, id).is_some()))
}

pub fn entity_at(room: &Room, season: Season, x: i32, y: i32, decorations: bool) -> Option<usize> {
    room.entities.get(season).iter().enumerate().rev().find_map(|(i, e)| {
        if matches!(e, Entity::Decoration { .. }) != decorations {
            return None;
        }
        let (ex, ey, w, h) = e.rect();
        (x >= ex && x < ex + w && y >= ey && y < ey + h).then_some(i)
    })
}

pub fn move_entity(room: &mut Room, season: Season, idx: usize, x: i32, y: i32) {
    let (w, h) = room.entities.get(season)[idx].size();
    let (x, y) = clamp_pos(room, x, y, w, h);
    room.entities.get_mut(season)[idx].set_pos(x, y);
}

pub fn set_exit_rect(room: &mut Room, season: Season, idx: usize, nx: i32, ny: i32, nw: i32, nh: i32) {
    if let Entity::Exit { x, y, w, h, .. } = &mut room.entities.get_mut(season)[idx] {
        *x = nx;
        *y = ny;
        *w = nw.max(1);
        *h = nh.max(1);
    }
}

pub fn delete_entity(room: &mut Room, season: Season, idx: usize) -> Entity {
    room.entities.get_mut(season).remove(idx)
}

pub fn rename_entity(room: &mut Room, season: Season, idx: usize, new_id: &str) -> Result<(), String> {
    let new_id = new_id.trim();
    if new_id.is_empty() {
        return Err("ID cannot be empty".into());
    }
    if new_id.chars().any(char::is_whitespace) {
        return Err("ID cannot contain spaces".into());
    }
    if id_taken(room, season, new_id, Some(idx)) {
        return Err(format!("ID \"{new_id}\" is already used in this room"));
    }
    match &mut room.entities.get_mut(season)[idx] {
        Entity::Spawn { id, .. } | Entity::Carrot { id, .. } | Entity::Bowtie { id, .. } | Entity::DoubleJumpBowtie { id, .. } | Entity::Jumpshroom { id, .. } | Entity::Decoration { id, .. } | Entity::Bounceshroom { id, .. } | Entity::Hideshroom { id, .. } | Entity::Birds { id, .. } | Entity::Frogs { id, .. } | Entity::Smoke { id, .. } | Entity::Cloud { id, .. } | Entity::Chair { id, .. } | Entity::Bed { id, .. } | Entity::Tv { id, .. } | Entity::PicnicBasket { id, .. } | Entity::Lady { id, .. } | Entity::Exit { id, .. } => {
            *id = new_id.to_owned()
        }
    }
    Ok(())
}

pub fn default_player_spot(room: &Room, season: Season) -> (i32, i32) {
    let list = room.entities.get(season);
    let spot = list
        .iter()
        .find(|e| e.is_exit())
        .map(|e| {
            let (x, y, _, _) = arrival_rect(room.width, room.height, e);
            (x, y)
        })
        .or_else(|| list.iter().find(|e| matches!(e, Entity::Spawn { .. })).map(|e| e.pos()))
        .unwrap_or((room.width / 2 - 1, room.height / 2 - 1));
    clamp_pos(room, spot.0, spot.1, 2, 2)
}

pub fn convert_loss(room: &Room, sel: LayerSel) -> usize {
    match sel {
        LayerSel::Tile(l) => match room.layer(l) {
            Layered::Shared(_) => 0,
            Layered::PerSeason { summer, winter } => summer.cells.iter().zip(winter.cells.iter()).filter(|(a, b)| a != b).count(),
        },
        LayerSel::Entities => match &room.entities {
            Layered::Shared(_) => 0,
            Layered::PerSeason { summer, winter } => {
                summer.iter().filter(|e| !winter.contains(e)).count() + winter.iter().filter(|e| !summer.contains(e)).count()
            }
        },
    }
}

pub fn convert_to_per_season(room: &mut Room, sel: LayerSel) {
    match sel {
        LayerSel::Tile(l) => room.layer_mut(l).make_per_season(),
        LayerSel::Entities => room.entities.make_per_season(),
    }
}

pub fn convert_to_shared(room: &mut Room, sel: LayerSel, keep: Season) {
    match sel {
        LayerSel::Tile(l) => room.layer_mut(l).make_shared(keep),
        LayerSel::Entities => room.entities.make_shared(keep),
    }
}

pub fn valid_room_id(id: &str) -> Result<(), String> {
    if id.is_empty() {
        return Err("Room ID cannot be empty".into());
    }
    if !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return Err("Room ID may only use letters, digits, _ and -".into());
    }
    Ok(())
}

pub fn valid_size(w: i32, h: i32) -> Result<(), String> {
    if !(4..=512).contains(&w) || !(4..=512).contains(&h) {
        return Err("Width and height must be between 4 and 512".into());
    }
    Ok(())
}

pub fn room_ids(data: &LevelData) -> Vec<String> {
    data.rooms.keys().cloned().collect()
}

pub fn exit_ids(data: &LevelData, room_id: &str, season: Season) -> Vec<String> {
    data.rooms
        .get(room_id)
        .map(|r| r.entities.get(season).iter().filter(|e| e.is_exit()).map(|e| e.id().to_owned()).collect())
        .unwrap_or_default()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkStatus {
    Unset,
    TargetMissing,
    OneWay,
    Both,
}

pub fn link_status(data: &LevelData, room_id: &str, exit: &Entity, season: Season) -> LinkStatus {
    let Entity::Exit { id, to_room, to_exit, .. } = exit else { return LinkStatus::Unset };
    if to_room.is_empty() && to_exit.is_empty() {
        return LinkStatus::Unset;
    }
    let Some(target) = data.rooms.get(to_room).and_then(|r| {
        r.entities.get(season).iter().find(|e| e.is_exit() && e.id() == to_exit)
    }) else {
        return LinkStatus::TargetMissing;
    };
    match target {
        Entity::Exit { to_room: br, to_exit: be, .. } if br == room_id && be == id => LinkStatus::Both,
        _ => LinkStatus::OneWay,
    }
}

pub fn incoming_exits(data: &LevelData, room_id: &str) -> usize {
    data.rooms.iter().filter(|(rid, _)| rid.as_str() != room_id).map(|(_, r)| exits_to(r, room_id).count()).sum()
}
