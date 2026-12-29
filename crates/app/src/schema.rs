//! Mirror of python/molcanvas/schema.py.
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ligand { pub hetid: String, pub chain: String, pub position: String, pub smiles: String, pub inchikey: String }

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Interaction {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub lig_atom_indices: Vec<usize>,
    pub lig_xyz: [f64; 3],
    pub prot_chain: String,
    pub prot_resn: String,
    pub prot_resi: String,
    pub prot_atom_indices: Vec<usize>,
    pub prot_xyz: [f64; 3],
    pub distance: f64,
    pub angle: Option<f64>,
    pub is_ring_or_centroid: bool,
    pub source: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout { pub atoms: Vec<(String, f64, f64)>, pub bonds: Vec<(usize, usize, f64)> }

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Analysis { pub ligand: Ligand, pub interactions: Vec<Interaction>, pub layout: Option<Layout> }

#[cfg(test)]
mod tests {
    #[test]
    fn matches_python_fixture() {
        let text = include_str!("../../../tests/interaction_fixture.json");
        let parsed: super::Analysis = serde_json::from_str(text).unwrap();
        let original: serde_json::Value = serde_json::from_str(text).unwrap();
        assert_eq!(serde_json::to_value(parsed).unwrap(), original);
    }
}
