use crate::geometry::*;
use crate::model::*;
use crate::tiles::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TilesetInfo {
    pub id: String,
    pub cols: i32,
    pub rows: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub severity: Severity,
    pub room: Option<String>,
    pub message: String,
    pub pos: Option<(i32, i32)>,
}

fn issue(severity: Severity, room: Option<&str>, message: String, pos: Option<(i32, i32)>) -> Issue {
    Issue { severity, room: room.map(str::to_owned), message, pos }
}

pub fn validate_overrides(overrides: &Overrides, tilesets: &[TilesetInfo]) -> Vec<Issue> {
    overrides
        .keys()
        .filter(|id| !tilesets.iter().any(|t| &t.id == *id))
        .map(|id| issue(Severity::Error, None, format!("tiles.ron: override names unknown tileset \"{id}\""), None))
        .collect()
}

pub fn validate_level(data: &LevelData, tilesets: &[TilesetInfo], overrides: &Overrides) -> Vec<Issue> {
    let mut out = validate_overrides(overrides, tilesets);
    let lv = &data.level;
    match data.rooms.get(&lv.start_room) {
        None => out.push(issue(
            Severity::Error,
            None,
            format!("start_room \"{}\" does not exist", lv.start_room),
            None,
        )),
        Some(room) => {
            let ok = room
                .entities
                .get(lv.start_season)
                .iter()
                .any(|e| matches!(e, Entity::Spawn { id, .. } if *id == lv.start_spawn));
            if !ok {
                out.push(issue(
                    Severity::Error,
                    Some(&lv.start_room),
                    format!(
                        "start_spawn \"{}\" is not a Spawn in this room in {}",
                        lv.start_spawn,
                        lv.start_season.name()
                    ),
                    None,
                ));
            }
        }
    }
    for id in data.rooms.keys() {
        out.extend(validate_room(data, id, tilesets, overrides));
    }
    out
}

fn is_solid(room: &Room, season: Season, overrides: &Overrides, x: i32, y: i32) -> bool {
    if x < 0 || y < 0 || x >= room.width || y >= room.height {
        return true;
    }
    match room.layer(TileLayer::Midground).get(season).get(x, y) {
        Some(c) => behavior_of(overrides, c.tileset()) == Behavior::Solid,
        None => false,
    }
}

fn rect_solid(room: &Room, season: Season, overrides: &Overrides, r: (i32, i32, i32, i32)) -> Option<(i32, i32)> {
    for y in r.1..r.1 + r.3 {
        for x in r.0..r.0 + r.2 {
            if is_solid(room, season, overrides, x, y) {
                return Some((x, y));
            }
        }
    }
    None
}

pub fn validate_room(data: &LevelData, room_id: &str, tilesets: &[TilesetInfo], overrides: &Overrides) -> Vec<Issue> {
    let Some(room) = data.rooms.get(room_id) else { return Vec::new() };
    let rid = Some(room_id);
    let mut out: Vec<Issue> = Vec::new();

    for layer in TileLayer::ALL {
        let mut seen_unknown: BTreeSet<&str> = BTreeSet::new();
        let mut seen_fixed: BTreeSet<(&str, i32, i32)> = BTreeSet::new();
        let l = room.layer(layer);
        let grids: Vec<(Option<Season>, &TileGrid)> = match l {
            Layered::Shared(g) => vec![(None, g)],
            Layered::PerSeason { summer, winter } => {
                vec![(Some(Season::Summer), summer), (Some(Season::Winter), winter)]
            }
        };
        for (_, g) in grids {
            for y in 0..g.height {
                for x in 0..g.width {
                    let Some(c) = g.get(x, y) else { continue };
                    let id = c.tileset();
                    let Some(info) = tilesets.iter().find(|t| t.id == id) else {
                        if seen_unknown.insert(id) {
                            out.push(issue(
                                Severity::Error,
                                rid,
                                format!("{}: unknown tileset \"{id}\"", layer.name()),
                                Some((x, y)),
                            ));
                        }
                        continue;
                    };
                    if let Some((col, row)) = c.fixed_pos().as_ref().map(|(c, r)| (c, r)) {
                        let bad = *col < 0 || *row < 0 || *col >= info.cols || *row >= info.rows;
                        if bad && seen_fixed.insert((id, *col, *row)) {
                            out.push(issue(
                                Severity::Error,
                                rid,
                                format!(
                                    "{}: Fixed({id}, {col}, {row}) is outside the {}x{} sheet",
                                    layer.name(),
                                    info.cols,
                                    info.rows
                                ),
                                Some((x, y)),
                            ));
                        }
                    }
                }
            }
        }
    }

    let shared = room.entities.is_shared();
    let start = &data.level;
    for season in Season::ALL {
        let st = format!(" ({})", season.name());
        let tag = if shared { String::new() } else { format!(" ({})", season.name()) };
        let list = room.entities.get(season);

        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for e in list {
            *counts.entry(e.id()).or_default() += 1;
        }
        for (id, n) in counts {
            if n > 1 {
                out.push(issue(Severity::Error, rid, format!("duplicate entity id \"{id}\"{tag}"), None));
            }
        }

        for e in list {
            let (x, y) = e.pos();
            match e {
                Entity::Spawn { id, .. } => {
                    let kind = "spawn";
                    if rect_solid(room, season, overrides, e.rect()).is_some() {
                        out.push(issue(
                            Severity::Warning,
                            rid,
                            format!("{kind} \"{id}\" overlaps solid midground{st}"),
                            Some((x, y)),
                        ));
                    }
                    if !is_solid(room, season, overrides, x, y - 1) && !is_solid(room, season, overrides, x + 1, y - 1) {
                        out.push(issue(
                            Severity::Warning,
                            rid,
                            format!("{kind} \"{id}\" has no ground below it{st}"),
                            Some((x, y)),
                        ));
                    }
                    if matches!(e, Entity::Spawn { .. }) && !(room_id == start.start_room && *id == start.start_spawn) {
                        out.push(issue(
                            Severity::Warning,
                            rid,
                            format!("spawn \"{id}\" is not the level's start_spawn, so it is unused{tag}"),
                            Some((x, y)),
                        ));
                    }
                }
                Entity::Carrot { id, .. } => {
                    if rect_solid(room, season, overrides, e.rect()).is_some() {
                        out.push(issue(
                            Severity::Warning,
                            rid,
                            format!("carrot \"{id}\" overlaps solid midground{st}"),
                            Some((x, y)),
                        ));
                    }
                }
                Entity::Decoration { .. } | Entity::Smoke { .. } | Entity::Bowtie { .. } | Entity::DoubleJumpBowtie { .. } | Entity::Jumpshroom { .. } | Entity::Cloud { .. } | Entity::Chair { .. } | Entity::Bed { .. } | Entity::Tv { .. } | Entity::PicnicBasket { .. } | Entity::Lady { .. } => {}
                Entity::Birds { id, .. } => {
                    if !is_solid(room, season, overrides, x, y - 1) {
                        out.push(issue(
                            Severity::Warning,
                            rid,
                            format!("birds \"{id}\" have no ground below them{st}"),
                            Some((x, y)),
                        ));
                    }
                }
                Entity::Frogs { id, .. } => {
                    if !is_solid(room, season, overrides, x, y - 1) {
                        out.push(issue(
                            Severity::Warning,
                            rid,
                            format!("frogs \"{id}\" have no ground below them{st}"),
                            Some((x, y)),
                        ));
                    }
                }
                Entity::Bounceshroom { id, .. } | Entity::Hideshroom { id, .. } => {
                    if rect_solid(room, season, overrides, e.rect()).is_some() {
                        out.push(issue(
                            Severity::Warning,
                            rid,
                            format!("shroom \"{id}\" overlaps solid midground{st}"),
                            Some((x, y)),
                        ));
                    }
                }
                Entity::Exit { id, trigger, to_room, to_exit, .. } => {
                    let edge = exit_edge(room.width, room.height, e);
                    if *trigger == Trigger::Edge && edge.is_none() {
                        out.push(issue(
                            Severity::Warning,
                            rid,
                            format!("edge exit \"{id}\" is not on the room boundary{tag}"),
                            Some((x, y)),
                        ));
                    }
                    let ar = arrival_rect(room.width, room.height, e);
                    if rect_solid(room, season, overrides, ar).is_some() {
                        out.push(issue(
                            Severity::Warning,
                            rid,
                            format!("arrival spot of exit \"{id}\" overlaps solid midground{st}"),
                            Some((ar.0, ar.1)),
                        ));
                    }
                    let Some(target) = data.rooms.get(to_room) else {
                        out.push(issue(
                            Severity::Warning,
                            rid,
                            format!("exit \"{id}\" points to missing room \"{to_room}\"{tag}"),
                            Some((x, y)),
                        ));
                        continue;
                    };
                    let tgt = target
                        .entities
                        .get(season)
                        .iter()
                        .find(|t| t.is_exit() && t.id() == to_exit);
                    let Some(tgt) = tgt else {
                        out.push(issue(
                            Severity::Warning,
                            rid,
                            format!("exit \"{id}\" points to missing exit \"{to_exit}\" in room \"{to_room}\"{tag}"),
                            Some((x, y)),
                        ));
                        continue;
                    };
                    let Entity::Exit { to_room: back_room, to_exit: back_exit, trigger: t_trigger, .. } = tgt else {
                        continue;
                    };
                    if back_room != room_id || back_exit != id {
                        out.push(issue(
                            Severity::Warning,
                            rid,
                            format!("exit \"{id}\" is one-way: \"{to_exit}\" in \"{to_room}\" does not point back{tag}"),
                            Some((x, y)),
                        ));
                    } else if *trigger == Trigger::Edge
                        && *t_trigger == Trigger::Edge
                        && (room_id, id.as_str()) <= (to_room.as_str(), to_exit.as_str())
                    {
                        let a = edge.map(|ed| along_edge_len(ed, e));
                        let b = exit_edge(target.width, target.height, tgt).map(|ed| along_edge_len(ed, tgt));
                        if let (Some(a), Some(b)) = (a, b) {
                            if a != b {
                                out.push(issue(
                                    Severity::Warning,
                                    rid,
                                    format!(
                                        "paired edge exits \"{id}\" and \"{to_room}/{to_exit}\" have different lengths ({a} vs {b}){tag}"
                                    ),
                                    Some((x, y)),
                                ));
                            }
                        }
                    }
                }
            }
        }
    }

    let mut seen = BTreeSet::new();
    out.retain(|i| seen.insert((i.severity == Severity::Error, i.message.clone(), i.pos)));
    out
}
