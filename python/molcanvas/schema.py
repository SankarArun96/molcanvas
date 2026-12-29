"""Interaction contract shared with the Rust structs in crates/app/src/schema.rs.

lig_atom_indices are 0-based positions in the exported ligand; prot_atom_indices are PyMOL atom indices.
"""
import json
from dataclasses import asdict, dataclass, field

TYPES = ("hydrogen_bond", "water_bridge", "salt_bridge", "pi_stack", "pi_cation_interaction",
         "halogen_bond", "hydrophobic", "metal_complex")


@dataclass
class Ligand:
    hetid: str
    chain: str
    position: str
    smiles: str
    inchikey: str


@dataclass
class Interaction:
    id: str
    type: str
    lig_atom_indices: list
    lig_xyz: list
    prot_chain: str
    prot_resn: str
    prot_resi: str
    prot_atom_indices: list
    prot_xyz: list
    distance: float
    angle: "float | None"
    is_ring_or_centroid: bool
    source: str

    def __post_init__(self):
        if self.type not in TYPES or self.source not in ("prolif", "plip_xml"):
            raise ValueError(f"bad type or source: {self.type}, {self.source}")


@dataclass
class Layout:
    atoms: list = field(default_factory=list)  # [element, x, y]
    bonds: list = field(default_factory=list)  # [begin, end, order]


@dataclass
class Result:
    ligand: Ligand
    interactions: list
    layout: "Layout | None" = None

    def to_json(self):
        return json.dumps(asdict(self))

    @classmethod
    def from_json(cls, text):
        d = json.loads(text)
        layout = d.get("layout")
        return cls(Ligand(**d["ligand"]), [Interaction(**i) for i in d["interactions"]],
                   Layout(**layout) if layout else None)
