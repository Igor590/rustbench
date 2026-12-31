//! Texture atlas packing: shelf-packs every project texture into one
//! power-of-two atlas and remaps cube UVs. Box-UV cubes are converted to
//! per-face UVs so each face keeps its original region inside the atlas
//! (mirrored box-UV cubes keep their mirrored rects as negative widths).

use crate::model::{Project, Texture, encode_png, new_uuid};

/// Result of a successful atlas pack.
#[derive(Clone, Debug)]
pub struct AtlasInfo {
    pub width: u32,
    pub height: u32,
    pub texture_count: usize,
    pub cube_count: usize,
}

/// Shelf-packing plan: `placements[i] = (x, y)` for input texture `i`.
#[derive(Clone, Debug)]
pub struct AtlasPlan {
    pub width: u32,
    pub height: u32,
    pub placements: Vec<(u32, u32)>,
}

/// Plans a power-of-two shelf layout for `sizes` (pixel dimensions).
/// Candidate widths are powers of two from the widest texture up to
/// `max_size`; the layout with the smallest area (then smallest height) wins.
/// Returns `None` when nothing fits.
pub fn plan_shelf(sizes: &[(u32, u32)], max_size: u32) -> Option<AtlasPlan> {
    if sizes.is_empty() {
        return None;
    }
    let norm: Vec<(u32, u32)> = sizes.iter().map(|&(w, h)| (w.max(1), h.max(1))).collect();
    let max_w = norm.iter().map(|s| s.0).max().unwrap_or(1);
    if max_w > max_size || norm.iter().any(|s| s.1 > max_size) {
        return None;
    }
    // Tallest first (then widest) gives short shelves.
    let mut order: Vec<usize> = (0..norm.len()).collect();
    order.sort_by(|&a, &b| norm[b].1.cmp(&norm[a].1).then(norm[b].0.cmp(&norm[a].0)));
    let mut best: Option<AtlasPlan> = None;
    let mut w = max_w.next_power_of_two();
    loop {
        let mut placements = vec![(0u32, 0u32); norm.len()];
        let mut x = 0u32;
        let mut y = 0u32;
        let mut shelf_h = 0u32;
        let mut fits = true;
        for &i in &order {
            let (iw, ih) = norm[i];
            if x > 0 && x + iw > w {
                y = y.saturating_add(shelf_h);
                x = 0;
                shelf_h = 0;
            }
            if y + ih > max_size {
                fits = false;
                break;
            }
            placements[i] = (x, y);
            x += iw;
            shelf_h = shelf_h.max(ih);
        }
        if fits {
            let height = (y + shelf_h).max(1).next_power_of_two();
            if height <= max_size {
                let area = (w as u64) * (height as u64);
                let better = match &best {
                    None => true,
                    Some(b) => {
                        let barea = (b.width as u64) * (b.height as u64);
                        area < barea || (area == barea && height < b.height)
                    }
                };
                if better {
                    best = Some(AtlasPlan { width: w, height, placements });
                }
            }
        }
        match w.checked_mul(2) {
            Some(next) if next <= max_size => w = next,
            _ => break,
        }
    }
    best
}

fn map_rect(rect: [f32; 4], info: &(f32, f32, f32, f32, String)) -> [f32; 4] {
    let (ox, oy, sx, sy, _) = info;
    [ox + rect[0] * sx, oy + rect[1] * sy, ox + rect[2] * sx, oy + rect[3] * sy]
}

/// Packs all textures of `project` into a single atlas texture and remaps
/// cube UVs. Returns `None` (leaving the project untouched) when fewer than
/// two textures exist or they do not fit within `max_size`.
pub fn pack_project_atlas(project: &mut Project, max_size: u32) -> Option<AtlasInfo> {
    if project.textures.len() < 2 {
        return None;
    }
    let sizes: Vec<(u32, u32)> = project.textures.iter().map(|t| (t.width, t.height)).collect();
    let plan = plan_shelf(&sizes, max_size)?;
    let (aw, ah) = (plan.width, plan.height);
    let mut rgba = vec![0u8; (aw as usize) * (ah as usize) * 4];
    // (offset x, offset y, uv->pixel scale x, uv->pixel scale y, old uuid)
    let mut remap: Vec<(f32, f32, f32, f32, String)> = Vec::with_capacity(project.textures.len());
    for (i, t) in project.textures.iter().enumerate() {
        let (ox, oy) = plan.placements[i];
        let tw = t.width as usize;
        let th = t.height as usize;
        if t.rgba.len() >= tw * th * 4 {
            for row in 0..th {
                let src = row * tw * 4;
                let dst = ((oy as usize + row) * aw as usize + ox as usize) * 4;
                rgba[dst..dst + tw * 4].copy_from_slice(&t.rgba[src..src + tw * 4]);
            }
        }
        // UV-pixel -> atlas-pixel scale (CPM skins often have a UV resolution
        // smaller than the PNG, e.g. 256 UV over 512 px).
        let sx = t.width as f32 / t.uv_width.max(1) as f32;
        let sy = t.height as f32 / t.uv_height.max(1) as f32;
        remap.push((ox as f32, oy as f32, sx, sy, t.uuid.clone()));
    }
    let atlas_uuid = new_uuid();
    let png = encode_png(aw, ah, &rgba).unwrap_or_default();
    let atlas = Texture {
        uuid: atlas_uuid.clone(),
        name: "atlas".to_string(),
        width: aw,
        height: ah,
        uv_width: aw,
        uv_height: ah,
        png,
        rgba,
        dirty: true,
    };
    let mut cube_count = 0usize;
    for cube in &mut project.cubes {
        if cube.box_uv {
            let Some(old_id) = cube.faces.iter().find_map(|f| f.texture.clone()) else {
                // Untextured colour cube: nothing to remap.
                continue;
            };
            let Some(info) = remap.iter().find(|r| r.4 == old_id) else { continue };
            let eff = cube.effective_uvs();
            for fi in 0..6 {
                cube.faces[fi].uv = map_rect(eff[fi], info);
                if cube.faces[fi].texture.is_some() {
                    cube.faces[fi].texture = Some(atlas_uuid.clone());
                }
            }
            cube.box_uv = false;
            cube.mirror_uv = false;
            cube_count += 1;
        } else {
            let mut touched = false;
            for face in &mut cube.faces {
                let Some(old_id) = face.texture.clone() else { continue };
                if let Some(info) = remap.iter().find(|r| r.4 == old_id) {
                    face.uv = map_rect(face.uv, info);
                    face.texture = Some(atlas_uuid.clone());
                    touched = true;
                }
            }
            if touched {
                cube_count += 1;
            }
        }
    }
    project.textures = vec![atlas];
    project.texture_width = aw;
    project.texture_height = ah;
    Some(AtlasInfo { width: aw, height: ah, texture_count: sizes.len(), cube_count })
}
