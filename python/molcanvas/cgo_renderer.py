"""3D overlay: dashed cylinders and centroid spheres, one CGO object per interaction class."""
from pymol import cgo

from .schema import Result

COLORS = {"hydrogen_bond": (0.2, 0.5, 1.0), "water_bridge": (0.5, 0.8, 1.0), "salt_bridge": (1.0, 0.85, 0.1),
          "pi_stack": (0.1, 0.8, 0.3), "pi_cation_interaction": (1.0, 0.5, 0.0),
          "halogen_bond": (0.1, 0.9, 0.9), "hydrophobic": (0.6, 0.6, 0.6), "metal_complex": (0.7, 0.3, 0.9)}


def dashes(a, b, color, dash=0.25, gap=0.18, radius=0.06):
    length = sum((q - p) ** 2 for p, q in zip(a, b)) ** 0.5
    out, start = [], 0.0
    while length and start < length:
        ends = [[p + (q - p) * t / length for p, q in zip(a, b)] for t in (start, min(start + dash, length))]
        out += [cgo.CYLINDER, *ends[0], *ends[1], radius, *color, *color]
        start += dash + gap
    return out


def clear(cmd):
    cmd.delete("mc_int_*")
    cmd.delete("mc_pocket")
    cmd.label("mc_labelled", "''") if "mc_labelled" in cmd.get_names("selections") else None
    cmd.delete("mc_labelled")


def render(cmd, text):
    result = Result.from_json(text)
    clear(cmd)
    groups, residues = {}, []
    for hit in result.interactions:
        color = COLORS[hit.type]
        items = groups.setdefault(hit.type, [])
        items += dashes(hit.lig_xyz, hit.prot_xyz, color)
        if hit.is_ring_or_centroid:
            for point in (hit.lig_xyz, hit.prot_xyz):
                items += [cgo.COLOR, *color, cgo.SPHERE, *point, 0.3]
        residues.append("index " + "+".join(map(str, hit.prot_atom_indices)))
    view = cmd.get_view()
    for kind, items in groups.items():
        cmd.load_cgo(items, f"mc_int_{kind}")
    if residues:
        cmd.select("mc_pocket", f"byres ({' or '.join(residues)})", enable=0)
        cmd.show("sticks", "mc_pocket and not hydro")
        cmd.select("mc_labelled", "mc_pocket and name CA", enable=0)
        cmd.label("mc_labelled", '"%s%s" % (resn, resi)')
    cmd.set_view(view)
    return f"{len(result.interactions)} interactions: " + ", ".join(sorted(groups))
