"""Clean-room reader for PLIP's report.xml. Contains no PLIP code and never imports PLIP.

Atoms are matched by coordinates only: serial numbers in the report may be shifted by OpenBabel.
"""
import json
import math
import xml.etree.ElementTree as ET

from .geometry import centroid
from .schema import Interaction, Result

TOLERANCE = 0.15
# tag -> (schema type, distance field, angle field)
KINDS = {"hydrophobic_interaction": ("hydrophobic", "dist", None),
         "hydrogen_bond": ("hydrogen_bond", "dist_d-a", "don_angle"),
         "water_bridge": ("water_bridge", "dist_a-w", "don_angle"),
         "salt_bridge": ("salt_bridge", "dist", None),
         "pi_stack": ("pi_stack", "centdist", "angle"),
         "pi_cation_interaction": ("pi_cation_interaction", "dist", None),
         "halogen_bond": ("halogen_bond", "dist", "don_angle"),
         "metal_complex": ("metal_complex", "dist", None)}


def _xyz(node, tag):
    found = node.find(tag)
    return None if found is None else [float(found.findtext(k)) for k in "xyz"]


def match(point, atoms, rings=()):
    """Positions in `atoms` (rows ending in x, y, z) for a point: nearest atom, else ring centroid."""
    near = min(range(len(atoms)), key=lambda i: math.dist(point, atoms[i][-3:]), default=None)
    if near is not None and math.dist(point, atoms[near][-3:]) <= TOLERANCE:
        return [near]
    for ring in rings:
        if math.dist(point, centroid([atoms[i][-3:] for i in ring])) <= TOLERANCE * 3:
            return list(ring)
    return []


def parse(text, ligand, lig_atoms, rec_atoms, rings=()):
    """Return (interactions, skipped count). Atom rows follow interactions_prolif._part."""
    if "<!DOCTYPE" in text or "<!ENTITY" in text:
        raise ValueError("report.xml must not contain a DTD")
    wanted = (ligand.hetid, ligand.chain, ligand.position)
    sites = [s for s in ET.fromstring(text).iter("bindingsite")
             if tuple((s.findtext(f"identifiers/{k}") or "").strip() for k in ("hetid", "chain", "position")) == wanted]
    if not sites:
        raise ValueError("report.xml has no binding site for ligand " + " ".join(wanted))
    heavy = [i for i, a in enumerate(lig_atoms) if a[6] != "H"]
    rows = [lig_atoms[i] for i in heavy]
    local = [[heavy.index(i) for i in ring] for ring in rings]
    out, skipped = [], 0
    for tag, (kind, dist_tag, angle_tag) in KINDS.items():
        for n, node in enumerate(sites[0].iter(tag)):
            if kind == "metal_complex":
                ends = [_xyz(node, "metalcoo"), _xyz(node, "targetcoo")]
                if ends[0] and ends[1] and not match(ends[0], rows):
                    ends.reverse()
            else:
                ends = [_xyz(node, "ligcoo"), _xyz(node, "protcoo")]
            key = [(node.findtext(k) or "").strip() for k in ("reschain", "restype", "resnr")]
            residue = [a for a in rec_atoms if [a[2], a[3], a[4]] == key]
            li = match(ends[0], rows, local) if ends[0] else []
            if not li or not residue or not ends[1]:
                skipped += 1
                continue
            pi = match(ends[1], residue)
            # A ring or charge centre has no atom of its own: keep the residue and the reported point.
            atoms = [residue[i] for i in pi] if pi else residue
            angle = node.findtext(angle_tag) if angle_tag else None
            out.append(Interaction(
                f"plip:{kind}:{n}", kind, [heavy[i] for i in li], ends[0], key[0], key[1], key[2],
                [a[1] for a in atoms], ends[1], float(node.findtext(dist_tag)),
                float(angle) if angle else None, len(li) > 1 or not pi, "plip_xml"))
    return out, skipped


def analyze(payload):
    from rdkit import Chem

    from . import interactions_prolif as engine

    data = json.loads(payload)
    mol = engine._molecule(data["ligand"])
    result = engine.describe(mol, data["ligand"]["atoms"])
    rings = [list(r) for r in Chem.GetSymmSSSR(mol)]
    result.interactions, skipped = parse(data["report"], result.ligand, data["ligand"]["atoms"],
                                         data["receptor"]["atoms"], rings)
    if skipped:
        print(f"PLIP import: {skipped} interactions could not be matched to the loaded structure")
    return result.to_json()
