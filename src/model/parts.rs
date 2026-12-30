//! Vanilla CPM part definitions, ported from CustomPlayerModels
//! (`PlayerPartValues`, `RootModelValues`, `DirectParts`).

#[derive(Clone, Copy, Debug)]
pub struct PartDef {
    pub name: &'static str,
    /// Runtime store id for vanilla player parts (ordinal), 0 for custom roots.
    pub store_id: i64,
    pub pos: [f32; 3],
    pub offset: [f32; 3],
    pub size: [f32; 3],
    pub uv: [f32; 2],
    pub mcscale: f32,
    pub mirror: bool,
    /// Rotation added on import for direct parts (degrees).
    pub rotation: [f32; 3],
    /// Part from which position/rotation is copied (`RootModelType.copyFrom`).
    pub copy_from: Option<&'static str>,
    pub is_custom_root: bool,
}

pub const PLAYER_PARTS: &[PartDef] = &[
    PartDef {
        name: "head",
        store_id: 0,
        pos: [0.0, 0.0, 0.0],
        offset: [-4.0, -8.0, -4.0],
        size: [8.0, 8.0, 8.0],
        uv: [0.0, 0.0],
        mcscale: 0.0,
        mirror: false,
        rotation: [0.0, 0.0, 0.0],
        copy_from: None,
        is_custom_root: false,
    },
    PartDef {
        name: "body",
        store_id: 1,
        pos: [0.0, 0.0, 0.0],
        offset: [-4.0, 0.0, -2.0],
        size: [8.0, 12.0, 4.0],
        uv: [16.0, 16.0],
        mcscale: 0.0,
        mirror: false,
        rotation: [0.0, 0.0, 0.0],
        copy_from: None,
        is_custom_root: false,
    },
    PartDef {
        name: "left_arm",
        store_id: 2,
        pos: [5.0, 2.0, 0.0],
        offset: [-1.0, -2.0, -2.0],
        size: [4.0, 12.0, 4.0],
        uv: [32.0, 48.0],
        mcscale: 0.0,
        mirror: false,
        rotation: [0.0, 0.0, 0.0],
        copy_from: None,
        is_custom_root: false,
    },
    PartDef {
        name: "right_arm",
        store_id: 3,
        pos: [-5.0, 2.0, 0.0],
        offset: [-3.0, -2.0, -2.0],
        size: [4.0, 12.0, 4.0],
        uv: [40.0, 16.0],
        mcscale: 0.0,
        mirror: false,
        rotation: [0.0, 0.0, 0.0],
        copy_from: None,
        is_custom_root: false,
    },
    PartDef {
        name: "left_leg",
        store_id: 4,
        pos: [1.9, 12.0, 0.0],
        offset: [-2.0, 0.0, -2.0],
        size: [4.0, 12.0, 4.0],
        uv: [16.0, 48.0],
        mcscale: 0.0,
        mirror: false,
        rotation: [0.0, 0.0, 0.0],
        copy_from: None,
        is_custom_root: false,
    },
    PartDef {
        name: "right_leg",
        store_id: 5,
        pos: [-1.9, 12.0, 0.0],
        offset: [-2.0, 0.0, -2.0],
        size: [4.0, 12.0, 4.0],
        uv: [0.0, 16.0],
        mcscale: 0.0,
        mirror: false,
        rotation: [0.0, 0.0, 0.0],
        copy_from: None,
        is_custom_root: false,
    },
];

const ELYTRA_LEFT_ROT: f32 = 15.0;
const ELYTRA_RIGHT_ROT: f32 = 15.0;

pub const ROOT_TYPES: &[PartDef] = &[
    PartDef {
        name: "cape",
        store_id: 0,
        pos: [0.0, 0.0, 2.0],
        offset: [-5.0, 0.0, -1.0],
        size: [10.0, 16.0, 1.0],
        uv: [0.0, 0.0],
        mcscale: 0.0,
        mirror: false,
        rotation: [-6.0, 180.0, 0.0],
        copy_from: None,
        is_custom_root: true,
    },
    PartDef {
        name: "elytra_left",
        store_id: 0,
        pos: [5.0, 0.0, 2.0],
        offset: [-10.0, 0.0, 0.0],
        size: [10.0, 20.0, 2.0],
        uv: [22.0, 0.0],
        mcscale: 1.0,
        mirror: false,
        rotation: [ELYTRA_LEFT_ROT, 0.0, -ELYTRA_LEFT_ROT],
        copy_from: None,
        is_custom_root: true,
    },
    PartDef {
        name: "elytra_right",
        store_id: 0,
        pos: [-5.0, 0.0, 2.0],
        offset: [0.0, 0.0, 0.0],
        size: [10.0, 20.0, 2.0],
        uv: [22.0, 0.0],
        mcscale: 1.0,
        mirror: true,
        rotation: [ELYTRA_RIGHT_ROT, 0.0, ELYTRA_RIGHT_ROT],
        copy_from: None,
        is_custom_root: true,
    },
    PartDef {
        name: "armor_helmet",
        store_id: 0,
        pos: [0.0, 0.0, 0.0],
        offset: [-4.0, -8.0, -4.0],
        size: [8.0, 8.0, 8.0],
        uv: [0.0, 0.0],
        mcscale: 1.0,
        mirror: false,
        rotation: [0.0, 0.0, 0.0],
        copy_from: Some("head"),
        is_custom_root: true,
    },
    PartDef {
        name: "armor_body",
        store_id: 0,
        pos: [0.0, 0.0, 0.0],
        offset: [-4.0, 0.0, -2.0],
        size: [8.0, 12.0, 4.0],
        uv: [16.0, 16.0],
        mcscale: 1.0,
        mirror: false,
        rotation: [0.0, 0.0, 0.0],
        copy_from: Some("body"),
        is_custom_root: true,
    },
    PartDef {
        name: "armor_left_arm",
        store_id: 0,
        pos: [5.0, 2.0, 0.0],
        offset: [-1.0, -2.0, -2.0],
        size: [4.0, 12.0, 4.0],
        uv: [40.0, 16.0],
        mcscale: 1.0,
        mirror: true,
        rotation: [0.0, 0.0, 0.0],
        copy_from: Some("left_arm"),
        is_custom_root: true,
    },
    PartDef {
        name: "armor_right_arm",
        store_id: 0,
        pos: [-5.0, 2.0, 0.0],
        offset: [-3.0, -2.0, -2.0],
        size: [4.0, 12.0, 4.0],
        uv: [40.0, 16.0],
        mcscale: 1.0,
        mirror: false,
        rotation: [0.0, 0.0, 0.0],
        copy_from: Some("right_arm"),
        is_custom_root: true,
    },
    PartDef {
        name: "armor_leggings_body",
        store_id: 0,
        pos: [0.0, 0.0, 0.0],
        offset: [-4.0, 0.0, -2.0],
        size: [8.0, 12.0, 4.0],
        uv: [16.0, 16.0],
        mcscale: 0.5,
        mirror: false,
        rotation: [0.0, 0.0, 0.0],
        copy_from: Some("body"),
        is_custom_root: true,
    },
    PartDef {
        name: "armor_left_leg",
        store_id: 0,
        pos: [1.9, 12.0, 0.0],
        offset: [-2.0, 0.0, -2.0],
        size: [4.0, 12.0, 4.0],
        uv: [0.0, 16.0],
        mcscale: 0.5,
        mirror: true,
        rotation: [0.0, 0.0, 0.0],
        copy_from: Some("left_leg"),
        is_custom_root: true,
    },
    PartDef {
        name: "armor_right_leg",
        store_id: 0,
        pos: [-1.9, 12.0, 0.0],
        offset: [-2.0, 0.0, -2.0],
        size: [4.0, 12.0, 4.0],
        uv: [0.0, 16.0],
        mcscale: 0.5,
        mirror: false,
        rotation: [0.0, 0.0, 0.0],
        copy_from: Some("right_leg"),
        is_custom_root: true,
    },
    PartDef {
        name: "armor_left_foot",
        store_id: 0,
        pos: [1.9, 12.0, 0.0],
        offset: [-2.0, 0.0, -2.0],
        size: [4.0, 12.0, 4.0],
        uv: [0.0, 16.0],
        mcscale: 1.0,
        mirror: true,
        rotation: [0.0, 0.0, 0.0],
        copy_from: Some("left_leg"),
        is_custom_root: true,
    },
    PartDef {
        name: "armor_right_foot",
        store_id: 0,
        pos: [-1.9, 12.0, 0.0],
        offset: [-2.0, 0.0, -2.0],
        size: [4.0, 12.0, 4.0],
        uv: [0.0, 16.0],
        mcscale: 1.0,
        mirror: false,
        rotation: [0.0, 0.0, 0.0],
        copy_from: Some("right_leg"),
        is_custom_root: true,
    },
];

/// Slim (Alex) arm overrides; everything else matches the classic table.
pub fn player_part(name: &str, slim: bool) -> Option<PartDef> {
    let mut def = PLAYER_PARTS.iter().find(|p| p.name.eq_ignore_ascii_case(name)).copied()?;
    if slim {
        match name {
            "left_arm" => {
                def.offset = [-1.0, -2.0, -2.0];
                def.size = [3.0, 12.0, 4.0];
            }
            "right_arm" => {
                def.offset = [-2.0, -2.0, -2.0];
                def.size = [3.0, 12.0, 4.0];
            }
            _ => {}
        }
    }
    Some(def)
}

/// Looks up a CPM root part by name (player parts first, then root types).
pub fn lookup_root(name: &str, slim: bool) -> Option<PartDef> {
    if let Some(p) = player_part(name, slim) {
        return Some(p);
    }
    ROOT_TYPES.iter().find(|p| p.name.eq_ignore_ascii_case(name)).copied()
}

pub fn is_custom_root(name: &str) -> bool {
    ROOT_TYPES.iter().any(|p| p.name.eq_ignore_ascii_case(name))
}

pub fn is_known_root(name: &str) -> bool {
    PLAYER_PARTS.iter().any(|p| p.name.eq_ignore_ascii_case(name)) || is_custom_root(name)
}
