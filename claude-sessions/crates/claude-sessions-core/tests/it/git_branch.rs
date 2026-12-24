use crate::support::{make_temp_dir, repo, write};
use claude_sessions_core::git_branch::{GitBranchReader, WorkPlace, current};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

#[test]
fn a_worktree_named_like_its_branch_repeats_it() {
    let repeats = |branch: Option<&str>, worktree: Option<&str>| {
        WorkPlace {
            root: "/r".into(),
            repo: "r".into(),
            branch: branch.map(String::from),
            worktree: worktree.map(String::from),
        }
        .worktree_repeats_branch()
    };
    assert!(repeats(Some("ui-ux-quality"), Some("ui-ux-quality")));
    assert!(repeats(Some("bugfix/fix-int-tests"), Some("fix-int-tests")));
    assert!(repeats(Some("a/b"), Some("a-b")));
    assert!(!repeats(Some("main"), Some("thu-nghiem")));
    assert!(!repeats(None, Some("fix-int-tests")));
    assert!(!repeats(Some("main"), None));
}

#[test]
fn git_branch_plain_repo() {
    let d = repo("ref: refs/heads/bugfix/T6IR-31\n");
    assert_eq!(
        current(d.path().to_str().unwrap()).as_deref(),
        Some("bugfix/T6IR-31")
    );
}

#[test]
fn git_branch_from_subdirectory() {
    let d = repo("ref: refs/heads/bugfix/T6IR-31\n");
    let sub = d.path().join("a/b");
    fs::create_dir_all(&sub).unwrap();
    assert_eq!(
        current(sub.to_str().unwrap()).as_deref(),
        Some("bugfix/T6IR-31")
    );
}

#[test]
fn git_branch_worktree_relative_gitdir() {
    let root = make_temp_dir();
    write(
        &root.path().join("main/.git/worktrees/w/HEAD"),
        "ref: refs/heads/feature/x\n",
    );
    write(
        &root.path().join("w/.git"),
        "gitdir: ../main/.git/worktrees/w\n",
    );
    assert_eq!(
        current(root.path().join("w").to_str().unwrap()).as_deref(),
        Some("feature/x")
    );
}

#[test]
fn git_branch_worktree_subdir_relative_gitdir() {
    let root = make_temp_dir();
    write(
        &root.path().join("main/.git/worktrees/w/HEAD"),
        "ref: refs/heads/feature/x\n",
    );
    write(
        &root.path().join("w/.git"),
        "gitdir: ../main/.git/worktrees/w\n",
    );
    let sub = root.path().join("w/src");
    fs::create_dir_all(&sub).unwrap();
    assert_eq!(current(sub.to_str().unwrap()).as_deref(), Some("feature/x"));
}

#[test]
fn git_branch_worktree_absolute_gitdir() {
    let root = make_temp_dir();
    let gitdir = root.path().join("main/.git/worktrees/w");
    write(&gitdir.join("HEAD"), "ref: refs/heads/feature/x\n");
    write(
        &root.path().join("w/.git"),
        &format!("gitdir: {}\n", gitdir.display()),
    );
    assert_eq!(
        current(root.path().join("w").to_str().unwrap()).as_deref(),
        Some("feature/x")
    );
}

#[test]
fn git_branch_detached_is_nil() {
    let d = repo(&format!("{}\n", "a".repeat(40)));
    assert_eq!(current(d.path().to_str().unwrap()), None);
}

#[test]
fn git_branch_no_repo_is_nil() {
    assert_eq!(current(make_temp_dir().path().to_str().unwrap()), None);
}

#[test]
fn cached_branch_sees_checkout() {
    let d = repo("ref: refs/heads/main\n");
    let cwd = d.path().to_str().unwrap();
    let mut reader = GitBranchReader::new();
    assert_eq!(branch(&mut reader, cwd).as_deref(), Some("main"));
    assert_eq!(branch(&mut reader, cwd).as_deref(), Some("main"));
    assert_eq!(reader.head_reads(), 1);
    let head = d.path().join(".git/HEAD");
    fs::write(&head, "ref: refs/heads/feat\n").unwrap();
    let later = SystemTime::now() + Duration::from_secs(5);
    fs::File::options()
        .write(true)
        .open(&head)
        .unwrap()
        .set_modified(later)
        .unwrap();
    assert_eq!(branch(&mut reader, cwd).as_deref(), Some("feat"));
    fs::remove_dir_all(d.path().join(".git")).unwrap();
    assert_eq!(branch(&mut reader, cwd), None);
}

fn text(p: &Path) -> String {
    p.to_str().unwrap().to_string()
}

/// A main checkout at `<root>/<name>` on `branch`.
fn checkout(root: &Path, name: &str, branch: &str) -> PathBuf {
    let dir = root.join(name);
    write(
        &dir.join(".git/HEAD"),
        &format!("ref: refs/heads/{branch}\n"),
    );
    dir
}

/// A linked worktree `name` of the git dir `common`, checked out at `dir`.
fn worktree(common: &Path, dir: PathBuf, name: &str, branch: &str) -> PathBuf {
    let gitdir = common.join("worktrees").join(name);
    write(&gitdir.join("HEAD"), &format!("ref: refs/heads/{branch}\n"));
    write(&gitdir.join("commondir"), "../..\n");
    write(
        &dir.join(".git"),
        &format!("gitdir: {}\n", gitdir.display()),
    );
    dir
}

fn branch(reader: &mut GitBranchReader, cwd: &str) -> Option<String> {
    reader.place(&[cwd.to_string()]).and_then(|p| p.branch)
}

fn place(dirs: &[&Path]) -> Option<WorkPlace> {
    let dirs: Vec<String> = dirs.iter().map(|d| text(d)).collect();
    GitBranchReader::new().place(&dirs)
}

fn at(root: &Path, repo: &str, branch: &str, wt: Option<&str>) -> Option<WorkPlace> {
    Some(WorkPlace {
        root: text(root),
        repo: repo.into(),
        branch: Some(branch.into()),
        worktree: wt.map(String::from),
    })
}

/// Frontend, backend and the backend's worktree `fix-int-tests`.
fn talo() -> (tempfile::TempDir, PathBuf, PathBuf, PathBuf) {
    let root = make_temp_dir();
    let fe = checkout(root.path(), "talo6-dct-frontend", "master");
    let be = checkout(root.path(), "talo6-dct-backend", "master");
    let wt = worktree(
        &be.join(".git"),
        be.join(".worktrees/fix-int-tests"),
        "fix-int-tests",
        "bugfix/fix-int-tests",
    );
    (root, fe, be, wt)
}

fn in_worktree(wt: &Path) -> Option<WorkPlace> {
    at(
        wt,
        "talo6-dct-backend",
        "bugfix/fix-int-tests",
        Some("fix-int-tests"),
    )
}

#[test]
fn the_newest_worktree_wins() {
    let (_root, fe, be, wt) = talo();
    assert_eq!(place(&[&wt, &be, &fe]), in_worktree(&wt));
}

#[test]
fn a_return_to_the_main_checkout_keeps_the_worktree() {
    let (_root, fe, be, wt) = talo();
    assert_eq!(place(&[&be, &wt, &fe]), in_worktree(&wt));
}

#[test]
fn another_repo_drops_the_worktree() {
    let (_root, fe, be, wt) = talo();
    assert_eq!(
        place(&[&fe, &be, &wt]),
        at(&fe, "talo6-dct-frontend", "master", None)
    );
}

#[test]
fn a_directory_outside_any_repo_is_passed_over() {
    let (_root, fe, be, wt) = talo();
    let tmp = make_temp_dir();
    assert_eq!(place(&[tmp.path(), &wt, &be, &fe]), in_worktree(&wt));
    assert_eq!(place(&[tmp.path()]), None);
    assert_eq!(place(&[]), None);
}

#[test]
fn a_deleted_worktree_gives_the_one_before_it_or_the_main_checkout() {
    let root = make_temp_dir();
    let be = checkout(root.path(), "be", "master");
    let a = worktree(&be.join(".git"), be.join(".worktrees/a"), "a", "feat/a");
    let b = worktree(&be.join(".git"), be.join(".worktrees/b"), "b", "feat/b");
    fs::remove_dir_all(&b).unwrap();
    assert_eq!(place(&[&be, &b, &a]), at(&a, "be", "feat/a", Some("a")));
    fs::remove_dir_all(&a).unwrap();
    assert_eq!(place(&[&be, &b, &a]), at(&be, "be", "master", None));
}

#[test]
fn a_worktree_re_created_at_the_same_path_is_seen_again() {
    let root = make_temp_dir();
    let be = checkout(root.path(), "be", "master");
    let add = || worktree(&be.join(".git"), be.join(".worktrees/a"), "a", "feat/a");
    let a = add();
    let dirs = [text(&a)];
    let mut reader = GitBranchReader::new();
    assert_eq!(reader.place(&dirs), at(&a, "be", "feat/a", Some("a")));
    fs::remove_dir_all(&a).unwrap();
    assert_eq!(reader.place(&dirs), at(&be, "be", "master", None));
    add();
    assert_eq!(reader.place(&dirs), at(&a, "be", "feat/a", Some("a")));
}

#[test]
fn a_submodule_is_not_a_worktree() {
    let root = make_temp_dir();
    let main = checkout(root.path(), "main", "master");
    write(&main.join(".git/modules/lib/HEAD"), "ref: refs/heads/dev\n");
    write(&main.join("lib/.git"), "gitdir: ../.git/modules/lib\n");
    let lib = main.join("lib");
    assert_eq!(place(&[&lib]), at(&lib, "lib", "dev", None));
}

#[test]
fn a_bare_repo_gives_its_name_without_git() {
    let root = make_temp_dir();
    let wt = worktree(
        &root.path().join("app.git"),
        root.path().join("w"),
        "w",
        "main",
    );
    assert_eq!(place(&[&wt]), at(&wt, "app", "main", Some("w")));
}

#[test]
fn a_detached_head_has_no_branch() {
    let (_root, _fe, be, wt) = talo();
    write(
        &be.join(".git/worktrees/fix-int-tests/HEAD"),
        &"a".repeat(40),
    );
    let got = place(&[&wt]).unwrap();
    assert_eq!(got.branch, None);
    assert_eq!(got.worktree.as_deref(), Some("fix-int-tests"));
}

#[test]
fn a_subfolder_names_the_repo() {
    let (_root, _fe, be, _wt) = talo();
    let sub = be.join("userService");
    fs::create_dir_all(&sub).unwrap();
    assert_eq!(place(&[&sub]), at(&be, "talo6-dct-backend", "master", None));
}

#[test]
fn a_worktree_folder_deleted_by_hand_is_not_used() {
    let root = make_temp_dir();
    let be = checkout(root.path(), "be", "master");
    let outside = worktree(&be.join(".git"), root.path().join("w"), "w", "feat/w");
    let dirs = [text(&be), text(&outside)];
    let mut reader = GitBranchReader::new();
    assert_eq!(reader.place(&dirs), at(&outside, "be", "feat/w", Some("w")));
    // The git dir under `.git/worktrees` stays, with its `HEAD`.
    fs::remove_dir_all(&outside).unwrap();
    assert_eq!(reader.place(&dirs), at(&be, "be", "master", None));
}

#[test]
fn unchanged_places_read_no_head_again() {
    let (_root, fe, be, wt) = talo();
    let dirs = [text(&be), text(&wt), text(&fe)];
    let mut reader = GitBranchReader::new();
    let first = reader.place(&dirs);
    let reads = reader.head_reads();
    assert_eq!(reads, 2);
    assert_eq!(reader.place(&dirs), first);
    assert_eq!(reader.head_reads(), reads);
}
