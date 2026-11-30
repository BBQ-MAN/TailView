use super::*;
use crate::testutil::TempDir;

fn names(c: &Collected, base: &Path) -> Vec<String> {
    c.files
        .iter()
        .map(|p| {
            p.strip_prefix(base)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect()
}

fn collect(paths: &[PathBuf], recursive: bool, limit: usize) -> Collected {
    collect_inputs(paths, recursive, limit, &CancelToken::default())
}

#[test]
fn a_folder_gives_its_image_files_in_natural_order() {
    let d = TempDir::new();
    for n in [
        "img10.png",
        "img2.png",
        "IMG1.JPG",
        "notes.txt",
        "a.TIF",
        ".hidden.png",
        ".tailview-tmp-1-0-ab",
    ] {
        d.write(n, b"x");
    }
    std::fs::create_dir(d.path().join("sub")).unwrap();
    d.write("sub/inner.png", b"x");
    let c = collect(&[d.path().to_path_buf()], false, 100);
    assert_eq!(
        names(&c, d.path()),
        [".hidden.png", "a.TIF", "IMG1.JPG", "img2.png", "img10.png"]
    );
    assert!(!c.truncated && c.problems.is_empty());
}

#[test]
fn recursive_descends_into_subfolders_but_not_through_links() {
    let d = TempDir::new();
    std::fs::create_dir_all(d.path().join("a/b")).unwrap();
    d.write("top.png", b"x");
    d.write("a/mid.png", b"x");
    d.write("a/b/deep.png", b"x");
    #[cfg(unix)]
    std::os::unix::fs::symlink(d.path(), d.path().join("a/loop")).unwrap();
    let c = collect(&[d.path().to_path_buf()], true, 100);
    assert_eq!(
        names(&c, d.path()),
        ["a/b/deep.png", "a/mid.png", "top.png"]
    );
    let flat = collect(&[d.path().to_path_buf()], false, 100);
    assert_eq!(names(&flat, d.path()), ["top.png"]);
}

#[test]
fn explicit_files_are_kept_whatever_their_extension_and_duplicates_collapse() {
    let d = TempDir::new();
    let a = d.write("noext", b"x");
    let b = d.write("pic.png", b"x");
    let c = collect(&[a.clone(), b.clone(), a.clone()], false, 100);
    assert_eq!(c.files, [a, b]);
}

#[test]
fn bad_inputs_are_reported_and_the_rest_continue() {
    let d = TempDir::new();
    let ok = d.write("ok.png", b"x");
    let gone = d.path().join("gone.png");
    let c = collect(&[gone.clone(), ok.clone()], false, 100);
    assert_eq!(c.files, [ok]);
    assert_eq!(c.problems.len(), 1);
    assert_eq!(c.problems[0].0, gone);
    assert_eq!(c.problems[0].1.kind, ErrorKind::NotFound);
}

#[test]
fn the_item_limit_stops_collecting_and_says_so() {
    let d = TempDir::new();
    for i in 0..10 {
        d.write(&format!("p{i:02}.png"), b"x");
    }
    let c = collect(&[d.path().to_path_buf()], false, 4);
    assert_eq!(c.files.len(), 4);
    assert!(c.truncated);
    assert_eq!(
        names(&c, d.path()),
        ["p00.png", "p01.png", "p02.png", "p03.png"]
    );
    let exact = collect(&[d.path().to_path_buf()], false, 10);
    assert_eq!(exact.files.len(), 10);
    assert!(!exact.truncated, "딱 상한만큼이면 잘린 것이 아니다");
}

#[test]
fn a_deep_tree_stops_at_the_depth_limit() {
    let d = TempDir::new();
    let mut p = d.path().to_path_buf();
    for i in 0..(MAX_DEPTH + 3) {
        p.push(format!("d{i}"));
    }
    std::fs::create_dir_all(&p).unwrap();
    std::fs::write(p.join("too_deep.png"), b"x").unwrap();
    let c = collect(&[d.path().to_path_buf()], true, 100);
    assert!(c.files.is_empty());
}

#[test]
fn a_cancelled_token_still_keeps_explicit_files_but_not_folder_contents() {
    let d = TempDir::new();
    let f = d.write("one.png", b"x");
    let t = CancelToken::default();
    t.cancel();
    let c = collect_inputs(std::slice::from_ref(&f), false, 100, &t);
    assert_eq!(c.files, [f]);
}

#[test]
fn cancelling_stops_the_walk() {
    let d = TempDir::new();
    for i in 0..5 {
        d.write(&format!("p{i}.png"), b"x");
    }
    let t = CancelToken::default();
    t.cancel();
    let c = collect_inputs(&[d.path().to_path_buf()], true, 100, &t);
    assert!(c.files.is_empty());
}
