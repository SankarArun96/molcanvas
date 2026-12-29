//! 2D interaction diagram. One SVG is both what is shown and what is exported.
use crate::schema::Analysis;
use crate::shell::Action;
use resvg::{tiny_skia, usvg};
use std::fmt::Write;

const SIZE: f64 = 800.0;

pub struct Node { pub x: f64, pub y: f64, pub label: String, pub selection: String }

fn escape(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;") }

fn color(kind: &str) -> &'static str {
    match kind {
        "hydrogen_bond" => "#2f7de1", "water_bridge" => "#6cb8e8", "salt_bridge" => "#d9a400",
        "pi_stack" => "#149c45", "pi_cation_interaction" => "#e8700a", "halogen_bond" => "#10a8a8",
        "metal_complex" => "#8a3ec4", _ => "#808080",
    }
}

/// Ligand in the middle; one node per residue on a ring, placed near the atoms it touches.
pub fn build(a: &Analysis) -> (String, Vec<Node>) {
    let atoms = a.layout.as_ref().map(|l| l.atoms.as_slice()).unwrap_or_default();
    let n = atoms.len().max(1) as f64;
    let (cx, cy) = atoms.iter().fold((0.0, 0.0), |s, p| (s.0 + p.1 / n, s.1 + p.2 / n));
    let reach = atoms.iter().map(|p| (p.1 - cx).hypot(p.2 - cy)).fold(1.0, f64::max);
    let scale = (170.0 / reach).min(45.0);
    let pos: Vec<(f64, f64)> =
        atoms.iter().map(|p| (SIZE / 2.0 + (p.1 - cx) * scale, SIZE / 2.0 - (p.2 - cy) * scale)).collect();

    let mut residues: Vec<(String, String, String, Vec<usize>)> = Vec::new();
    for (i, hit) in a.interactions.iter().enumerate() {
        let key = (&hit.prot_chain, &hit.prot_resn, &hit.prot_resi);
        match residues.iter_mut().find(|r| (&r.0, &r.1, &r.2) == key) {
            Some(r) => r.3.push(i),
            None => residues.push((key.0.clone(), key.1.clone(), key.2.clone(), vec![i])),
        }
    }
    let centre = |indices: &[usize]| {
        let points: Vec<_> = indices.iter().filter_map(|&i| pos.get(i)).collect();
        let n = points.len().max(1) as f64;
        points.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0 / n, s.1 + p.1 / n))
    };
    let angle = |r: &(String, String, String, Vec<usize>)| {
        let (x, y) = centre(&a.interactions[r.3[0]].lig_atom_indices);
        (y - SIZE / 2.0).atan2(x - SIZE / 2.0)
    };
    residues.sort_by(|l, r| angle(l).total_cmp(&angle(r)));
    let step = std::f64::consts::TAU / residues.len().max(1) as f64;
    let count = residues.len().max(1) as f64;
    let offset = residues.iter().enumerate().map(|(i, r)| angle(r) - i as f64 * step).sum::<f64>() / count;

    let mut svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="800" height="800" viewBox="0 0 800 800" font-family="sans-serif" font-size="15"><rect width="800" height="800" fill="#ffffff"/>"##);
    let mut nodes = Vec::new();
    let mut lines = String::new();
    for (i, (chain, resn, resi, hits)) in residues.iter().enumerate() {
        let t = offset + i as f64 * step;
        let (x, y) = (SIZE / 2.0 + 300.0 * t.cos(), SIZE / 2.0 + 300.0 * t.sin());
        for (k, &h) in hits.iter().enumerate() {
            let hit = &a.interactions[h];
            let (ax, ay) = centre(&hit.lig_atom_indices);
            let shift = (k as f64 - (hits.len() - 1) as f64 / 2.0) * 7.0;
            let _ = write!(lines, r#"<path d="M{:.1} {:.1}L{:.1} {:.1}" stroke="{}" stroke-width="2.5" stroke-dasharray="7 5"/>"#,
                x - shift * t.sin(), y + shift * t.cos(), ax, ay, color(&hit.kind));
        }
        nodes.push(Node { x, y, label: format!("{resn} {resi} {chain}"),
            selection: format!("chain '{chain}' and resi {resi}") });
    }
    svg += &lines;
    if let Some(layout) = &a.layout {
        for &(b, e, order) in &layout.bonds {
            if let (Some(p), Some(q)) = (pos.get(b), pos.get(e)) {
                let width = if order > 1.0 { 4.0 } else { 2.0 };
                let _ = write!(svg, r##"<path d="M{:.1} {:.1}L{:.1} {:.1}" stroke="#222" stroke-width="{width}"/>"##, p.0, p.1, q.0, q.1);
            }
        }
    }
    for (atom, p) in atoms.iter().zip(&pos) {
        if atom.0 != "C" {
            let _ = write!(svg, r##"<circle cx="{0:.1}" cy="{1:.1}" r="9" fill="#fff"/><text x="{0:.1}" y="{1:.1}" dy="5" text-anchor="middle">{2}</text>"##, p.0, p.1, escape(&atom.0));
        }
    }
    for node in &nodes {
        let _ = write!(svg, r##"<circle cx="{0:.1}" cy="{1:.1}" r="38" fill="#eef2f7" stroke="#445"/><text x="{0:.1}" y="{1:.1}" dy="5" text-anchor="middle">{2}</text>"##, node.x, node.y, escape(&node.label));
    }
    let mut kinds: Vec<&str> = a.interactions.iter().map(|i| i.kind.as_str()).collect();
    kinds.sort();
    kinds.dedup();
    for (i, kind) in kinds.iter().enumerate() {
        let _ = write!(svg, r#"<text x="12" y="{}" fill="{}">{}</text>"#, 22 + i * 19, color(kind), escape(&kind.replace('_', " ")));
    }
    (svg + "</svg>", nodes)
}

fn raster(svg: &str) -> Result<tiny_skia::Pixmap, String> {
    let mut options = usvg::Options::default();
    options.fontdb_mut().load_system_fonts();
    let tree = usvg::Tree::from_str(svg, &options).map_err(|e| e.to_string())?;
    let mut pixmap = tiny_skia::Pixmap::new(SIZE as u32, SIZE as u32).ok_or("no pixmap")?;
    resvg::render(&tree, tiny_skia::Transform::identity(), &mut pixmap.as_mut());
    Ok(pixmap)
}

#[derive(Default)]
pub struct Panel { svg: String, nodes: Vec<Node>, texture: Option<egui::TextureHandle>, stale: bool }

impl Panel {
    pub fn set(&mut self, analysis: Analysis) {
        (self.svg, self.nodes) = build(&analysis);
        self.stale = true;
    }

    pub fn clear(&mut self) { *self = Self::default(); }

    pub fn save(&self, path: &std::path::Path, png: bool) -> Result<(), Box<dyn std::error::Error>> {
        if png { raster(&self.svg)?.save_png(path)?; } else { std::fs::write(path, &self.svg)?; }
        Ok(())
    }

    pub fn show(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        if self.svg.is_empty() {
            ui.label("Run or import an analysis to see the 2D diagram.");
            return;
        }
        ui.horizontal(|ui| {
            if ui.button("Save SVG…").clicked() { actions.push(Action::SaveDiagram(false)); }
            if ui.button("Save PNG…").clicked() { actions.push(Action::SaveDiagram(true)); }
            ui.label("Click a residue to zoom to it in 3D.");
        });
        if std::mem::take(&mut self.stale) {
            match raster(&self.svg) {
                Ok(p) => {
                    let image = egui::ColorImage::from_rgba_premultiplied([SIZE as usize; 2], p.data());
                    self.texture = Some(ui.ctx().load_texture("diagram", image, Default::default()));
                }
                Err(e) => { ui.label(e); }
            }
        }
        let Some(texture) = &self.texture else { return };
        let side = ui.available_width().min(ui.available_height()).max(1.0);
        let r = ui.add(egui::Image::new((texture.id(), egui::Vec2::splat(side))).sense(egui::Sense::click()));
        if let Some(p) = r.clicked().then(|| r.interact_pointer_pos()).flatten() {
            let at = (p - r.rect.min) * (SIZE as f32 / side);
            if let Some(n) = self.nodes.iter().find(|n| (n.x - at.x as f64).hypot(n.y - at.y as f64) <= 38.0) {
                actions.push(Action::Call("zoom", n.selection.clone()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn builds_nodes_and_exports() {
        let a = serde_json::from_str(include_str!("../../../tests/interaction_fixture.json")).unwrap();
        let (svg, nodes) = super::build(&a);
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].selection, "chain 'A' and resi 10A");
        assert!(super::raster(&svg).unwrap().data().iter().any(|&b| b != 255));
    }
}
