use pymol_sys::PyMol;

// One test only: PyMOL allows a single singleton per process.
#[test]
fn start_run_command_stop() {
    let pymol = PyMol::start().expect("start PyMOL");
    pymol.run("fragment trp").expect("run command");
    assert_eq!(pymol.count_atoms("all").unwrap(), 24);
    pymol.run("remove hydrogens").expect("run command");
    assert_eq!(pymol.count_atoms("all").unwrap(), 14);
    pymol.run("select carbons, elem C").expect("select");
    let objects = pymol.objects().expect("objects");
    pymol.command("enable", ("carbons",)).expect("enable");
    assert!(pymol.objects().unwrap().contains(&("carbons".to_string(), true, true)));
    assert!(objects.iter().any(|(n, _, sel)| n == "carbons" && *sel));

    // Same positional call as the export dialog: filename, width, height, dpi, ray.
    let path = std::env::temp_dir().join("molcanvas-smoke.png");
    let _ = std::fs::remove_file(&path);
    pymol.command("set", ("ray_opaque_background", 0)).expect("set");
    pymol.command("png", (path.to_str().unwrap(), 320, 240, 96.0, 1)).expect("png");
    assert!(std::fs::metadata(&path).expect("png written").len() > 1000);
    assert!(!pymol.feedback().expect("feedback").is_empty());
}
