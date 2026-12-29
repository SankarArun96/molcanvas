# MolCanvas plugin API
Load a `.py` file with **Plugins > Load plugin…**. See `example_plugin.py`.

- `molcanvas_api.log(text)`: write to the Console.
- `molcanvas_api.add_menu_item(label, function)`: add a Plugins menu entry; the function takes no arguments.
- Use `from pymol import cmd` for the scene.

Plugins run on the main thread, so a slow one freezes the window. Errors show in the Console.
**A plugin has the same rights as the application. Load only files you trust.**
Plugins written for PyMOL's Qt or Tk menus will not work.
