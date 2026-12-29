# Example MolCanvas plugin
import molcanvas_api
from pymol import cmd


def count():
    molcanvas_api.log(f"{cmd.count_atoms()} atoms loaded")


molcanvas_api.add_menu_item("Count atoms", count)
molcanvas_api.log("example plugin loaded")
