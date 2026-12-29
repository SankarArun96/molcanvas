"""ProLIF engine. export() runs on the PyMOL thread; analyze() needs no PyMOL and runs on the worker."""
import json
import math

from .geometry import centroid
from .schema import Interaction, Layout, Ligand, Result

KINDS = {"HBDonor": "hydrogen_bond", "HBAcceptor": "hydrogen_bond", "Cationic": "salt_bridge",
         "Anionic": "salt_bridge", "FaceToFace": "pi_stack", "EdgeToFace": "pi_stack",
         "PiCation": "pi_cation_interaction", "CationPi": "pi_cation_interaction",
         "XBDonor": "halogen_bond", "XBAcceptor": "halogen_bond", "Hydrophobic": "hydrophobic",
         "MetalDonor": "metal_complex", "MetalAcceptor": "metal_complex"}
HALOGENS = {"F", "Cl", "Br", "I"}


def _part(cmd, selection):  # also used for PLIP import
    atoms = []
    cmd.iterate_state(1, selection, "atoms.append((model, index, chain, resn, resi, name, elem, x, y, z))",
                      space={"atoms": atoms})
    return {"mol": cmd.get_str("sdf", selection, 1), "atoms": atoms}


def export(cmd, ligand, receptor, need_hydrogens=True):
    ligand = f"({ligand})"
    pocket = f"byres (({receptor}) within 8 of {ligand}) and not {ligand}"
    for label, sele in (("Ligand", ligand), ("Receptor", pocket)):
        if not cmd.count_atoms(sele):
            hint = " (no atoms within 8 A of the ligand)" if label == "Receptor" else ""
            raise ValueError(f"{label} selection matches nothing{hint}")
        if need_hydrogens and not cmd.count_atoms(f"({sele}) and hydro"):
            raise ValueError(f"{label} has no hydrogens. Use 'Add hydrogens', then run again.")
    return json.dumps({"ligand": _part(cmd, ligand), "receptor": _part(cmd, pocket)})


def _molecule(part):
    from rdkit import Chem

    mol = Chem.MolFromMolBlock(part["mol"].split("$$$$")[0], removeHs=False)
    if mol is None or mol.GetNumAtoms() != len(part["atoms"]):
        raise ValueError("RDKit could not read the PyMOL export (check bond orders and charges)")
    conf = mol.GetConformer()
    for atom, row in zip(mol.GetAtoms(), part["atoms"]):
        _, _, chain, resn, resi, name, _, *xyz = row
        if math.dist(conf.GetAtomPosition(atom.GetIdx()), xyz) > 0.01:
            raise ValueError("atom order differs between PyMOL export and atom table")
        number = int("".join(c for c in resi if c.isdigit() or c == "-") or 0)
        atom.SetMonomerInfo(Chem.AtomPDBResidueInfo(name, residueName=resn, residueNumber=number, chainId=chain))
    return mol


def _anchor(kind, indices, atoms):
    """Choose the atoms that define one end of an interaction."""
    heavy = [i for i in indices if atoms[i][6] != "H"] or list(indices)
    if kind == "halogen_bond":
        return [next((i for i in heavy if atoms[i][6] in HALOGENS), heavy[0])]
    if kind in ("hydrogen_bond", "hydrophobic", "metal_complex"):
        return heavy[:1]
    return heavy


def warm_up():
    """Import the heavy libraries ahead of the first analysis."""
    import prolif  # noqa: F401
    from rdkit.Chem import AllChem  # noqa: F401


def analyze(payload):
    import prolif as plf
    from rdkit import Chem
    from rdkit.Chem import AllChem

    data = json.loads(payload)
    lig_atoms, rec_atoms = data["ligand"]["atoms"], data["receptor"]["atoms"]
    lig, rec = _molecule(data["ligand"]), _molecule(data["receptor"])
    fp = plf.Fingerprint([k for k in KINDS], count=True)
    fp.run_from_iterable([plf.Molecule.from_rdkit(lig)], plf.Molecule.from_rdkit(rec),
                         residues="all", progress=False, n_jobs=1)
    found = {}
    for pair in fp.ifp[0].values():
        for name, hits in pair.items():
            kind = KINDS[name]
            for hit in hits:
                li = _anchor(kind, hit["parent_indices"]["ligand"], lig_atoms)
                pi = _anchor(kind, hit["parent_indices"]["protein"], rec_atoms)
                first = rec_atoms[pi[0]]
                ident = f"{kind}:{first[0]}:{'.'.join(str(rec_atoms[i][1]) for i in pi)}:{'.'.join(map(str, li))}"
                angle = next((float(v) for k, v in hit.items() if k.lower().endswith("angle")), None)
                if kind == "hydrophobic":  # one contact per residue: the closest
                    ident = f"{kind}:{first[0]}:{first[2]}:{first[4]}"
                    if ident in found and found[ident].distance <= float(hit["distance"]):
                        continue
                found[ident] = Interaction(
                    ident, kind, li, centroid([lig_atoms[i][7:] for i in li]), first[2], first[3], first[4],
                    [rec_atoms[i][1] for i in pi], centroid([rec_atoms[i][7:] for i in pi]),
                    float(hit["distance"]), angle, len(li) > 1 or len(pi) > 1, "prolif")
    result = describe(lig, lig_atoms)
    result.interactions = list(found.values())
    return result.to_json()


def describe(lig, lig_atoms):
    """Ligand identity and 2D depiction, with no interactions yet."""
    from rdkit import Chem
    from rdkit.Chem import AllChem

    flat = Chem.RemoveHs(lig)
    smiles = Chem.MolToSmiles(flat)
    try:
        key = Chem.MolToInchiKey(flat) or ""
    except Exception:  # RDKit builds without InChI support
        key = ""
    # Depiction keeps every atom so that lig_atom_indices stay valid.
    drawing = Chem.Mol(lig)
    AllChem.Compute2DCoords(drawing)
    pos = drawing.GetConformer()
    layout = Layout(
        [[a.GetSymbol(), pos.GetAtomPosition(a.GetIdx()).x, pos.GetAtomPosition(a.GetIdx()).y] for a in drawing.GetAtoms()],
        [[b.GetBeginAtomIdx(), b.GetEndAtomIdx(), b.GetBondTypeAsDouble()] for b in drawing.GetBonds()])
    head = lig_atoms[0]
    return Result(Ligand(head[3], head[2], head[4], smiles, key), [], layout)
