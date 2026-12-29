"""Synthetic report: it checks our reading of the format, not real PLIP output."""
import pytest

from molcanvas.interactions_plip_xml import parse
from molcanvas.schema import Ligand

LIG = Ligand("LIG", "L", "1", "", "")


def atom(index, resn, resi, chain, elem, x, y=0.0):
    return ["m", index, chain, resn, resi, elem, elem, x, y, 0.0]


def point(tag, x, y=0.0):
    return f"<{tag}><x>{x}</x><y>{y}</y><z>0</z></{tag}>"


def report(body):
    return ("<report><bindingsite><identifiers><hetid>LIG</hetid><chain>L</chain><position>1</position>"
            f"</identifiers><interactions>{body}</interactions></bindingsite></report>")


RES = "<resnr>10</resnr><restype>SER</restype><reschain>A</reschain>"
LIGAND = [atom(1, "LIG", "1", "L", "H", 9), atom(2, "LIG", "1", "L", "O", 0)]
PROTEIN = [atom(7, "SER", "10", "A", "O", 3)]


def hbond(ligx):
    return (f"<hydrogen_bond>{RES}<dist_d-a>3.0</dist_d-a><don_angle>160</don_angle>"
            f"<donoridx>9999</donoridx>{point('ligcoo', ligx)}{point('protcoo', 3)}</hydrogen_bond>")


def test_shifted_serials_are_ignored():
    hits, skipped = parse(report(hbond(0.1)), LIG, LIGAND, PROTEIN)
    assert skipped == 0
    assert (hits[0].lig_atom_indices, hits[0].prot_atom_indices, hits[0].angle) == ([1], [7], 160)


def test_too_far_is_skipped_not_guessed():
    assert parse(report(hbond(0.5)), LIG, LIGAND, PROTEIN) == ([], 1)


def test_ring_centroid():
    ring = [atom(i, "LIG", "1", "L", "C", x, y) for i, (x, y) in enumerate([(1, 0), (-1, 0), (0, 1), (0, -1)])]
    body = f"<pi_stack>{RES}<centdist>3.5</centdist>{point('ligcoo', 0)}{point('protcoo', 3.5)}</pi_stack>"
    hits, _ = parse(report(body), LIG, ring, PROTEIN, [[0, 1, 2, 3]])
    assert hits[0].lig_atom_indices == [0, 1, 2, 3] and hits[0].is_ring_or_centroid


def test_rejects_dtd_and_unknown_ligand():
    with pytest.raises(ValueError):
        parse("<!DOCTYPE x><report/>", LIG, LIGAND, PROTEIN)
    with pytest.raises(ValueError):
        parse("<report/>", LIG, LIGAND, PROTEIN)
