use level_format::{Level, LevelData, Overview, Room};
use std::collections::BTreeMap;

const MAX_HISTORY: usize = 200;

#[derive(Clone, Debug)]
pub struct RoomChange {
    pub id: String,
    pub before: Option<Room>,
    pub after: Option<Room>,
}

#[derive(Clone, Debug)]
pub struct MetaChange {
    pub before: (Level, Overview),
    pub after: (Level, Overview),
}

impl MetaChange {
    pub fn level_changed(&self) -> bool {
        self.before.0 != self.after.0
    }
    pub fn overview_changed(&self) -> bool {
        self.before.1 != self.after.1
    }
}

#[derive(Clone, Debug)]
pub struct Edit {
    pub label: String,
    pub changes: Vec<RoomChange>,
    pub meta: Option<MetaChange>,
    pub renames: Vec<(String, String)>,
}

#[derive(Clone, Debug, Default)]
pub struct Applied {
    pub label: String,
    pub ids: Vec<String>,
    pub level_changed: bool,
    pub overview_changed: bool,
    pub renames: Vec<(String, String)>,
    pub forward: bool,
}

pub struct EditRecorder {
    label: String,
    before: BTreeMap<String, Option<Room>>,
    meta_before: Option<(Level, Overview)>,
    renames: Vec<(String, String)>,
}

impl EditRecorder {
    pub fn new(label: impl Into<String>) -> Self {
        EditRecorder { label: label.into(), before: BTreeMap::new(), meta_before: None, renames: Vec::new() }
    }

    pub fn touch(&mut self, data: &LevelData, id: &str) {
        self.before.entry(id.to_owned()).or_insert_with(|| data.rooms.get(id).cloned());
    }

    pub fn touch_meta(&mut self, data: &LevelData) {
        if self.meta_before.is_none() {
            self.meta_before = Some((data.level.clone(), data.overview.clone()));
        }
    }

    pub fn rename(&mut self, from: &str, to: &str) {
        self.renames.push((from.to_owned(), to.to_owned()));
    }

    pub fn finish(self, data: &LevelData) -> Option<Edit> {
        let changes: Vec<RoomChange> = self
            .before
            .into_iter()
            .filter_map(|(id, before)| {
                let after = data.rooms.get(&id).cloned();
                (before != after).then_some(RoomChange { id, before, after })
            })
            .collect();
        let meta = self.meta_before.and_then(|before| {
            let after = (data.level.clone(), data.overview.clone());
            (before != after).then_some(MetaChange { before, after })
        });
        let renames = if changes.is_empty() { Vec::new() } else { self.renames };
        (!changes.is_empty() || meta.is_some()).then_some(Edit { label: self.label, changes, meta, renames })
    }
}

#[derive(Default)]
pub struct History {
    undo: Vec<Edit>,
    redo: Vec<Edit>,
}

fn apply(data: &mut LevelData, edit: &Edit, forward: bool) -> Applied {
    let mut ids = Vec::new();
    for c in &edit.changes {
        let state = if forward { &c.after } else { &c.before };
        match state {
            Some(r) => {
                data.rooms.insert(c.id.clone(), r.clone());
            }
            None => {
                data.rooms.remove(&c.id);
            }
        }
        ids.push(c.id.clone());
    }
    let mut applied = Applied { label: edit.label.clone(), ids, renames: edit.renames.clone(), forward, ..Default::default() };
    if let Some(m) = &edit.meta {
        let (level, overview) = if forward { &m.after } else { &m.before };
        data.level = level.clone();
        data.overview = overview.clone();
        applied.level_changed = m.level_changed();
        applied.overview_changed = m.overview_changed();
    }
    applied
}

impl History {
    pub fn push(&mut self, edit: Edit) {
        self.redo.clear();
        self.undo.push(edit);
        if self.undo.len() > MAX_HISTORY {
            self.undo.remove(0);
        }
    }

    pub fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|e| e.label.as_str())
    }

    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|e| e.label.as_str())
    }

    pub fn undo(&mut self, data: &mut LevelData) -> Option<Applied> {
        let edit = self.undo.pop()?;
        let applied = apply(data, &edit, false);
        self.redo.push(edit);
        Some(applied)
    }

    pub fn redo(&mut self, data: &mut LevelData) -> Option<Applied> {
        let edit = self.redo.pop()?;
        let applied = apply(data, &edit, true);
        self.undo.push(edit);
        Some(applied)
    }
}
