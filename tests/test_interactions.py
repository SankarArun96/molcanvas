import json
from pathlib import Path

import pytest

from molcanvas import interactions_prolif as engine
from molcanvas.geometry import centroid
from molcanvas.schema import Result

FIXTURE = Path(__file__).with_name("interaction_fixture.json")


def test_centroid():
    assert centroid([[0, 0, 0], [2, 0, 0], [1, 3, 0]]) == [1, 1, 0]
    with pytest.raises(ValueError):
        centroid([])


def test_schema_round_trip():
    text = FIXTURE.read_text()
    assert json.loads(Result.from_json(text).to_json()) == json.loads(text)


def test_pymol_to_prolif_to_cgo():
    pymol2 = pytest.importorskip("pymol2")
    from molcanvas import cgo_renderer

    with pymol2.PyMOL() as p:
        cmd = p.cmd
        cmd.fragment("phe", "rec")
        ring = "name CG+CD1+CD2+CE1+CE2+CZ"
        # Stack the two rings face to face, 3.8 A apart.
        cmd.orient(f"rec and {ring}")
        cmd.create("lig", "rec and not (name N+CA+C+O) and not (elem H and neighbor name N+CA+C)")
        cmd.translate([0, 0, 3.8], "lig", camera=1)
        cmd.alter("lig", "resn='LIG'; chain='L'")
        out = engine.analyze(engine.export(cmd, "lig", "rec"))
        result = Result.from_json(out)
        kinds = {i.type for i in result.interactions}
        assert "pi_stack" in kinds, kinds
        assert any(i.is_ring_or_centroid for i in result.interactions)
        cgo_renderer.render(cmd, out)
        assert "mc_int_pi_stack" in cmd.get_names("objects")
        cgo_renderer.clear(cmd)
        assert "mc_int_pi_stack" not in cmd.get_names("objects")


def test_missing_hydrogens_is_reported():
    pymol2 = pytest.importorskip("pymol2")
    with pymol2.PyMOL() as p:
        p.cmd.fragment("phe", "rec")
        p.cmd.fragment("ala", "lig")
        p.cmd.remove("hydro")
        with pytest.raises(ValueError, match="no hydrogens"):
            engine.export(p.cmd, "lig", "rec")


def test_plip_import_end_to_end():
    pymol2 = pytest.importorskip("pymol2")
    from molcanvas import interactions_plip_xml as plip

    with pymol2.PyMOL() as p:
        p.cmd.fragment("phe", "rec")
        p.cmd.fragment("ala", "lig")
        p.cmd.alter("lig", "resn='LIG'; chain='L'; resi='1'")
        payload = json.loads(engine.export(p.cmd, "lig", "rec", False))
        lig, rec = payload["ligand"]["atoms"][0], payload["receptor"]["atoms"][0]
        xyz = lambda tag, a: f"<{tag}><x>{a[7]}</x><y>{a[8]}</y><z>{a[9]}</z></{tag}>"
        payload["report"] = (
            "<report><bindingsite><identifiers><hetid>LIG</hetid><chain>L</chain><position>1</position></identifiers>"
            f"<hydrophobic_interaction><resnr>{rec[4]}</resnr><restype>{rec[3]}</restype><reschain>{rec[2]}</reschain>"
            f"<dist>3.5</dist>{xyz('ligcoo', lig)}{xyz('protcoo', rec)}</hydrophobic_interaction></bindingsite></report>")
        result = Result.from_json(plip.analyze(json.dumps(payload)))
        assert [i.source for i in result.interactions] == ["plip_xml"]
        assert result.layout.atoms
