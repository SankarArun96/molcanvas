from molcanvas.plugin_loader import load


def test_errors_and_exit_are_returned(tmp_path):
    for body, expected in [("raise RuntimeError('boom')", "boom"), ("import sys; sys.exit(3)", "SystemExit"),
                           ("x = (", "SyntaxError")]:
        plugin = tmp_path / "p.py"
        plugin.write_text(body)
        assert expected in load(str(plugin))


def test_good_plugin(tmp_path):
    plugin = tmp_path / "p.py"
    plugin.write_text("x = 1")
    assert load(str(plugin)) is None
