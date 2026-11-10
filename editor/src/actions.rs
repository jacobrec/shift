use raylib::prelude::KeyboardKey;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ActionId {
    ToolSelect,
    ToolBrush,
    ToolEyedropper,
    ToolErase,
    ToolRect,
    ToolFill,
    PaintModeToggle,
    RotateTile,
    BrushSmaller,
    BrushBigger,
    LayerActivate(u8),
    LayerToggleVisible(u8),
    ToggleScope,
    SeasonToggle,
    ToggleGrid,
    ToggleHazards,
    FitRoom,
    GameScale,
    Overview,
    Undo,
    Redo,
    DeleteSelected,
    SelectAll,
    Copy,
    Cut,
    Paste,
    Bake,
    Unbake,
    Cancel,
    Save,
    NewRoom,
    RoomPicker,
    RenameRoom,
    ResizeRoom,
    DeleteRoom,
    CreateReturnExit,
    Play,
    PlayFromCursor,
    Help,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub key: KeyboardKey,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

pub const fn key(key: KeyboardKey) -> Shortcut {
    Shortcut { key, ctrl: false, shift: false, alt: false }
}
pub const fn ctrl(key: KeyboardKey) -> Shortcut {
    Shortcut { key, ctrl: true, shift: false, alt: false }
}
pub const fn shift(key: KeyboardKey) -> Shortcut {
    Shortcut { key, ctrl: false, shift: true, alt: false }
}
pub const fn ctrl_shift(key: KeyboardKey) -> Shortcut {
    Shortcut { key, ctrl: true, shift: true, alt: false }
}

impl Shortcut {
    pub fn text(&self) -> String {
        let mut s = String::new();
        if self.ctrl {
            s += "Ctrl+";
        }
        if self.alt {
            s += "Alt+";
        }
        if self.shift && !matches!(self.key, KeyboardKey::KEY_SLASH) {
            s += "Shift+";
        }
        s + &key_name(self.key, self.shift)
    }
}

fn key_name(k: KeyboardKey, shift: bool) -> String {
    use KeyboardKey::*;
    match k {
        KEY_GRAVE => "~".into(),
        KEY_LEFT_BRACKET => "[".into(),
        KEY_RIGHT_BRACKET => "]".into(),
        KEY_SLASH if shift => "?".into(),
        KEY_ZERO | KEY_ONE | KEY_TWO | KEY_THREE | KEY_FOUR | KEY_FIVE => ((b'0' + (k as u8 - KEY_ZERO as u8)) as char).to_string(),
        KEY_TAB => "Tab".into(),
        KEY_DELETE => "Del".into(),
        KEY_ESCAPE => "Esc".into(),
        other => format!("{other:?}").trim_start_matches("KEY_").to_owned(),
    }
}

pub struct Action {
    pub id: ActionId,
    pub label: &'static str,
    pub group: &'static str,
    pub keys: &'static [Shortcut],
    pub icon: u16,
}

use ActionId::*;
use KeyboardKey as K;

const fn a(id: ActionId, label: &'static str, group: &'static str, keys: &'static [Shortcut], icon: u16) -> Action {
    Action { id, label, group, keys, icon }
}

pub const ACTIONS: &[Action] = &[
    a(ToolSelect, "Select", "Tools", &[key(K::KEY_V)], 21),
    a(ToolBrush, "Brush", "Tools", &[key(K::KEY_B)], 22),
    a(ToolRect, "Rectangle", "Tools", &[key(K::KEY_R)], 0),
    a(ToolFill, "Fill", "Tools", &[key(K::KEY_F)], 0),
    a(ToolEyedropper, "Eyedropper", "Tools", &[key(K::KEY_I)], 27),
    a(ToolErase, "Erase", "Tools", &[key(K::KEY_E)], 28),
    a(PaintModeToggle, "Terrain / Tile mode", "Tools", &[key(K::KEY_T)], 0),
    a(RotateTile, "Rotate tile (Tile mode)", "Tools", &[key(K::KEY_Q)], 0),
    a(BrushSmaller, "Smaller brush", "Tools", &[key(K::KEY_LEFT_BRACKET)], 0),
    a(BrushBigger, "Bigger brush", "Tools", &[key(K::KEY_RIGHT_BRACKET)], 0),
    a(LayerActivate(0), "Activate Background", "Layers", &[key(K::KEY_ONE)], 0),
    a(LayerActivate(1), "Activate Midground", "Layers", &[key(K::KEY_TWO)], 0),
    a(LayerActivate(2), "Activate Decoration", "Layers", &[key(K::KEY_THREE)], 0),
    a(LayerActivate(3), "Activate Foreground", "Layers", &[key(K::KEY_FOUR)], 0),
    a(LayerActivate(4), "Activate Entities", "Layers", &[key(K::KEY_FIVE)], 0),
    a(LayerToggleVisible(0), "Show/hide Background", "Layers", &[shift(K::KEY_ONE)], 44),
    a(LayerToggleVisible(1), "Show/hide Midground", "Layers", &[shift(K::KEY_TWO)], 44),
    a(LayerToggleVisible(2), "Show/hide Decoration", "Layers", &[shift(K::KEY_THREE)], 44),
    a(LayerToggleVisible(3), "Show/hide Foreground", "Layers", &[shift(K::KEY_FOUR)], 44),
    a(LayerToggleVisible(4), "Show/hide Entities", "Layers", &[shift(K::KEY_FIVE)], 44),
    a(ToggleScope, "Shared / per-season (active layer)", "Layers", &[key(K::KEY_S)], 0),
    a(SeasonToggle, "Switch season", "Season", &[key(K::KEY_TAB)], 0),
    a(ToggleGrid, "Grid", "View", &[key(K::KEY_G)], 96),
    a(ToggleHazards, "Season hazards", "View", &[key(K::KEY_H)], 0),
    a(FitRoom, "Fit room", "View", &[ctrl(K::KEY_ZERO)], 106),
    a(GameScale, "Game scale (24 px)", "View", &[ctrl(K::KEY_ONE)], 0),
    a(Overview, "Level overview", "View", &[key(K::KEY_M)], 0),
    a(Undo, "Undo", "Edit", &[ctrl(K::KEY_Z)], 56),
    a(Redo, "Redo", "Edit", &[ctrl_shift(K::KEY_Z), ctrl(K::KEY_Y)], 57),
    a(DeleteSelected, "Delete / clear selection", "Edit", &[key(K::KEY_DELETE), key(K::KEY_BACKSPACE)], 9),
    a(SelectAll, "Select all (active layer)", "Edit", &[ctrl(K::KEY_A)], 0),
    a(Copy, "Copy tiles", "Edit", &[ctrl(K::KEY_C)], 0),
    a(Cut, "Cut tiles", "Edit", &[ctrl(K::KEY_X)], 0),
    a(Paste, "Paste tiles", "Edit", &[ctrl(K::KEY_V)], 0),
    a(Bake, "Bake auto tiles to fixed", "Edit", &[ctrl(K::KEY_B)], 0),
    a(Unbake, "Unbake fixed tiles to auto", "Edit", &[ctrl_shift(K::KEY_B)], 0),
    a(Cancel, "Cancel / deselect", "Edit", &[key(K::KEY_ESCAPE)], 0),
    a(Save, "Save", "File", &[ctrl(K::KEY_S)], 6),
    a(NewRoom, "New room", "File", &[ctrl(K::KEY_N)], 8),
    a(RoomPicker, "Room picker", "File", &[ctrl(K::KEY_P)], 0),
    a(RenameRoom, "Rename room...", "Rooms", &[], 0),
    a(ResizeRoom, "Resize room...", "Rooms", &[], 0),
    a(DeleteRoom, "Delete room...", "Rooms", &[], 0),
    a(CreateReturnExit, "Create return exit", "Rooms", &[], 0),
    a(Play, "Play / back to editor", "File", &[key(K::KEY_GRAVE)], 131),
    a(PlayFromCursor, "Play from cursor", "File", &[shift(K::KEY_GRAVE)], 131),
    a(Help, "Help", "File", &[key(K::KEY_F1), shift(K::KEY_SLASH)], 193),
];

pub fn get(id: ActionId) -> &'static Action {
    ACTIONS.iter().find(|a| a.id == id).expect("action registered in ACTIONS")
}

pub fn tooltip(id: ActionId) -> String {
    let a = get(id);
    match a.keys.first() {
        Some(s) => format!("{} ({})", a.label, s.text()),
        None => a.label.to_owned(),
    }
}

pub fn icon_label(id: ActionId, label: &str) -> String {
    let a = get(id);
    if a.icon > 0 {
        format!("#{}#{}", a.icon, label)
    } else {
        label.to_owned()
    }
}

pub const GROUPS: &[&str] = &["Tools", "Layers", "Season", "View", "Edit", "File", "Rooms"];
