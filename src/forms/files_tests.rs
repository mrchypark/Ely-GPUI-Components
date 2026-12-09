use std::fs;

use super::{PICTURES, dropped, file_name, taken};

#[test]
fn a_root_shows_its_whole_path() {
    assert_eq!(file_name(std::path::Path::new("/")), "/");
    assert_eq!(file_name(std::path::Path::new("/notes/plan.md")), "plan.md");
}

#[test]
fn drops_take_files_and_refuse_folders_extras_and_nothing() {
    let dir = std::env::temp_dir().join(format!("ely-drop-{}", std::process::id()));
    fs::create_dir_all(dir.join("folder")).unwrap();
    let (one, two) = (dir.join("one.txt"), dir.join("two.txt"));
    fs::write(&one, "1").unwrap();
    fs::write(&two, "2").unwrap();
    let both = [one.clone(), two.clone()];
    assert_eq!(dropped(&both, true), Ok(both.to_vec()));
    assert_eq!(dropped(&both, false), Err("one file at a time"));
    assert_eq!(
        dropped(std::slice::from_ref(&one), false),
        Ok(vec![one.clone()])
    );
    assert_eq!(
        dropped(&[one, dir.join("folder")], true),
        Err("files only, not folders")
    );
    assert_eq!(dropped(&[], true), Err("nothing was dropped"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_zone_of_pictures_takes_pictures_in_any_case_and_refuses_the_rest() {
    let dir = std::env::temp_dir().join(format!("ely-kinds-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let [photo, loud, note] = ["dunes.jpg", "STAIR.PNG", "notes.txt"].map(|name| {
        let path = dir.join(name);
        fs::write(&path, "x").unwrap();
        path
    });
    let both = [photo.clone(), loud.clone()];
    assert_eq!(taken(&both, true, &PICTURES), Ok(both.to_vec()));
    let mixed = [photo, note.clone()];
    assert_eq!(taken(&mixed, true, &PICTURES), Err("not a kind this takes"));
    let lone = std::slice::from_ref(&note);
    assert_eq!(
        taken(lone, false, &[]),
        Ok(lone.to_vec()),
        "no kinds takes any file"
    );
    fs::remove_dir_all(dir).unwrap();
}
