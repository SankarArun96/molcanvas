"""Run user plugins so that their errors are reported, not raised into the GUI.

Plugins get their own globals, but they are ordinary Python with full access. This is not a sandbox.
"""
import runpy
import traceback


def call(function, *args):
    try:
        function(*args)
    except BaseException:  # includes sys.exit() inside a plugin
        return traceback.format_exc()
    return None


def load(path):
    return call(runpy.run_path, path)
