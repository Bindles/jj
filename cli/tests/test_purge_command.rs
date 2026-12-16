// Copyright 2026 The Jujutsu Authors
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
// https://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

use crate::common::TestEnvironment;

#[test]
fn test_purge() {
    let test_env = TestEnvironment::default();
    test_env.add_config("snapshot.auto-track = 'glob:*.rs'");
    test_env.run_jj_in(".", ["git", "init", "repo"]).success();
    let work_dir = test_env.work_dir("repo");

    work_dir.write_file(".gitignore", "*.log\nignored_dir/\n");
    work_dir.write_file("tracked_dir/tracked.rs", "tracked");
    work_dir
        .run_jj(["file", "track", ".gitignore", "tracked_dir/tracked.rs"])
        .success();

    work_dir.write_file("tracked.rs", "tracked");
    work_dir.write_file("tracked_dir/untracked.txt", "untracked");
    work_dir.write_file("untracked.txt", "untracked");
    work_dir
        .create_dir("dir")
        .write_file("untracked.txt", "untracked");
    work_dir
        .create_dir("ignored_dir")
        .write_file("file.txt", "ignored");
    work_dir.write_file("ignored.log", "ignored");

    // Errors out when not run at the head operation
    let output = work_dir.run_jj(["purge", "--at-op", "@-"]);
    insta::assert_snapshot!(output, @"
    ------- stderr -------
    Error: This command must be able to update the working copy.
    Hint: Don't use --at-op.
    [EOF]
    [exit status: 1]
    ");

    // Dry run lists untracked files without deleting anything
    let output = work_dir.run_jj(["purge", "--dry-run"]);
    insta::assert_snapshot!(output.normalize_backslash(), @"
    ------- stderr -------
    Would remove dir/untracked.txt
    Would remove tracked_dir/untracked.txt
    Would remove untracked.txt
    Would remove 3 files totaling 27.0B.
    [EOF]
    ");
    assert!(work_dir.root().join("untracked.txt").exists());
    assert!(work_dir.root().join("dir/untracked.txt").exists());
    assert!(work_dir.root().join("tracked_dir/untracked.txt").exists());
    assert!(work_dir.root().join("ignored.log").exists());
    assert!(work_dir.root().join("ignored_dir/file.txt").exists());

    // Purge deletes untracked files, but not tracked or ignored files
    let output = work_dir.run_jj(["purge"]);
    insta::assert_snapshot!(output.normalize_backslash(), @"
    ------- stderr -------
    Removed dir/untracked.txt
    Removed tracked_dir/untracked.txt
    Removed untracked.txt
    Removed 3 files totaling 27.0B.
    [EOF]
    ");
    assert!(work_dir.root().join("tracked.rs").exists());
    assert!(work_dir.root().join(".gitignore").exists());
    assert!(!work_dir.root().join("untracked.txt").exists());
    assert!(!work_dir.root().join("dir").exists());
    // The directory still has a tracked file, so it is kept
    assert!(work_dir.root().join("tracked_dir/tracked.rs").exists());
    assert!(!work_dir.root().join("tracked_dir/untracked.txt").exists());
    assert!(work_dir.root().join("ignored.log").exists());
    assert!(work_dir.root().join("ignored_dir/file.txt").exists());

    // Nothing left to purge
    let output = work_dir.run_jj(["purge"]);
    insta::assert_snapshot!(output, @"
    ------- stderr -------
    Nothing to purge.
    [EOF]
    ");

    // Ignored files can be purged with --ignored
    let output = work_dir.run_jj(["purge", "--ignored"]);
    insta::assert_snapshot!(output.normalize_backslash(), @"
    ------- stderr -------
    Removed ignored.log
    Removed ignored_dir/file.txt
    Removed 2 files totaling 14.0B.
    [EOF]
    ");
    assert!(work_dir.root().join("tracked.rs").exists());
    assert!(work_dir.root().join(".gitignore").exists());
    assert!(!work_dir.root().join("ignored.log").exists());
    assert!(!work_dir.root().join("ignored_dir").exists());

    // Nothing left to purge
    let output = work_dir.run_jj(["purge", "--ignored"]);
    insta::assert_snapshot!(output, @"
    ------- stderr -------
    Nothing to purge.
    [EOF]
    ");
}

#[test]
fn test_purge_keeps_tracked_ignored_file() {
    let test_env = TestEnvironment::default();
    test_env.run_jj_in(".", ["git", "init", "repo"]).success();
    let work_dir = test_env.work_dir("repo");

    work_dir.write_file(".gitignore", "*.log\nignored_dir/\n");
    work_dir.write_file("tracked.log", "tracked");
    work_dir.write_file("ignored_dir/tracked.txt", "tracked");
    work_dir.write_file("ignored_dir/untracked.txt", "untracked");
    work_dir
        .run_jj([
            "file",
            "track",
            "--include-ignored",
            ".gitignore",
            "tracked.log",
            "ignored_dir/tracked.txt",
        ])
        .success();
    work_dir.write_file("untracked.log", "untracked");

    let output = work_dir.run_jj(["purge", "--ignored"]);
    insta::assert_snapshot!(output.normalize_backslash(), @"
    ------- stderr -------
    Removed ignored_dir/untracked.txt
    Removed untracked.log
    Removed 2 files totaling 18.0B.
    [EOF]
    ");
    assert!(work_dir.root().join("tracked.log").exists());
    assert!(work_dir.root().join(".gitignore").exists());
    assert!(work_dir.root().join("ignored_dir/tracked.txt").exists());
    assert!(!work_dir.root().join("ignored_dir/untracked.txt").exists());
    assert!(!work_dir.root().join("untracked.log").exists());
}

#[cfg(unix)]
#[test]
fn test_purge_symlink() {
    use std::os::unix::fs::symlink;

    let test_env = TestEnvironment::default();
    test_env.add_config("snapshot.auto-track = 'glob:*.rs'");
    test_env.run_jj_in(".", ["git", "init", "repo"]).success();
    let work_dir = test_env.work_dir("repo");

    work_dir.write_file("target.rs", "target");
    symlink("target.rs", work_dir.root().join("link")).unwrap();

    let output = work_dir.run_jj(["purge"]);
    insta::assert_snapshot!(output.normalize_backslash(), @"
    ------- stderr -------
    Removed link
    Removed 1 file totaling 9.0B.
    [EOF]
    ");
    assert!(work_dir.root().join("target.rs").exists());
    assert!(work_dir.root().join("link").symlink_metadata().is_err());
}

#[test]
fn test_purge_large_files() {
    let test_env = TestEnvironment::default();
    test_env.add_config(r#"snapshot.max-new-file-size = "10""#);
    test_env.run_jj_in(".", ["git", "init", "repo"]).success();
    let work_dir = test_env.work_dir("repo");

    work_dir.write_file("small.txt", "small");
    work_dir.write_file("large.txt", "01234567890123456789");

    // Large untracked files are kept by default
    let output = work_dir.run_jj(["purge"]);
    insta::assert_snapshot!(output, @"
    ------- stderr -------
    Warning: Refused to snapshot some files:
      large.txt: 20.0B (20 bytes); the maximum size allowed is 10.0B (10 bytes)
    Hint: This is to prevent large files from being added by accident. To fix this:
      * Add the file(s) to `.gitignore`
      * Run `jj config set --repo snapshot.max-new-file-size 20`
        This will increase the maximum file size allowed for new files, in this repository only.
      * Run `jj --config snapshot.max-new-file-size=20 status`
        This will increase the maximum file size allowed for new files, for this command only.
    Nothing to purge.
    [EOF]
    ");
    assert!(work_dir.root().join("small.txt").exists());
    assert!(work_dir.root().join("large.txt").exists());

    // Large untracked files can be purged with --untracked-large-files
    let output = work_dir.run_jj(["purge", "--untracked-large-files"]);
    insta::assert_snapshot!(output, @"
    ------- stderr -------
    Removed large.txt
    Removed 1 file totaling 20.0B.
    [EOF]
    ");
    assert!(work_dir.root().join("small.txt").exists());
    assert!(!work_dir.root().join("large.txt").exists());
}

#[test]
fn test_purge_paths_and_clean_alias() {
    let test_env = TestEnvironment::default();
    test_env.add_config("snapshot.auto-track = 'glob:*.rs'");
    test_env.run_jj_in(".", ["git", "init", "repo"]).success();
    let work_dir = test_env.work_dir("repo");

    work_dir.create_dir("a").write_file("one.txt", "a");
    work_dir.create_dir("b").write_file("two.txt", "bb");

    // `clean` is a hidden alias for `purge`
    let output = work_dir.run_jj(["clean", "a"]);
    insta::assert_snapshot!(output.normalize_backslash(), @"
    ------- stderr -------
    Removed a/one.txt
    Removed 1 file totaling 1.0B.
    [EOF]
    ");
    assert!(!work_dir.root().join("a").exists());
    assert!(work_dir.root().join("b/two.txt").exists());

    let output = work_dir.run_jj(["purge", "b"]);
    insta::assert_snapshot!(output.normalize_backslash(), @"
    ------- stderr -------
    Removed b/two.txt
    Removed 1 file totaling 2.0B.
    [EOF]
    ");
    assert!(!work_dir.root().join("b").exists());
}

#[test]
fn test_purge_respects_sparse_patterns() {
    let test_env = TestEnvironment::default();
    test_env.add_config("snapshot.auto-track = 'glob:*.rs'");
    test_env.run_jj_in(".", ["git", "init", "repo"]).success();
    let work_dir = test_env.work_dir("repo");

    work_dir.write_file("tracked.rs", "tracked");
    work_dir
        .create_dir("sparse")
        .write_file("tracked.rs", "tracked");
    work_dir
        .run_jj(["file", "track", "tracked.rs", "sparse/tracked.rs"])
        .success();
    work_dir
        .run_jj(["sparse", "set", "--remove", ".", "--add", "sparse"])
        .success();

    work_dir.write_file("untracked.txt", "outside sparse");
    work_dir.write_file("sparse/untracked.txt", "inside sparse");

    let output = work_dir.run_jj(["purge"]);
    insta::assert_snapshot!(output.normalize_backslash(), @"
    ------- stderr -------
    Removed sparse/untracked.txt
    Removed 1 file totaling 13.0B.
    [EOF]
    ");
    assert!(work_dir.root().join("untracked.txt").exists());
    assert!(work_dir.root().join("sparse/tracked.rs").exists());
    assert!(!work_dir.root().join("sparse/untracked.txt").exists());
}

#[test]
fn test_purge_unmatched_paths() {
    let test_env = TestEnvironment::default();
    test_env.add_config("snapshot.auto-track = 'none()'");
    test_env.run_jj_in(".", ["git", "init", "repo"]).success();
    let work_dir = test_env.work_dir("repo");

    // Missing explicit paths should warn, like other commands with path args.
    let output = work_dir.run_jj(["purge", "missing"]);
    insta::assert_snapshot!(output, @"
    ------- stderr -------
    Warning: No matching entries for paths: missing
    Nothing to purge.
    [EOF]
    ");

    // A tracked path exists, so it does not warn even though nothing is purged.
    work_dir.write_file("tracked.txt", "tracked");
    work_dir.run_jj(["file", "track", "tracked.txt"]).success();
    let output = work_dir.run_jj(["purge", "tracked.txt"]);
    insta::assert_snapshot!(output, @"
    ------- stderr -------
    Nothing to purge.
    [EOF]
    ");

    // An untracked working copy entry exists, so it does not warn.
    work_dir.write_file("untracked.txt", "untracked");
    let output = work_dir.run_jj(["purge", "--dry-run", "untracked.txt"]);
    insta::assert_snapshot!(output, @"
    ------- stderr -------
    Would remove untracked.txt
    Would remove 1 file totaling 9.0B.
    [EOF]
    ");
    assert!(work_dir.root().join("untracked.txt").exists());
}

#[test]
fn test_purge_respects_nested_gitignore() {
    let test_env = TestEnvironment::default();
    test_env.add_config("snapshot.auto-track = 'glob:*.rs'");
    test_env.run_jj_in(".", ["git", "init", "repo"]).success();
    let work_dir = test_env.work_dir("repo");

    work_dir.write_file(".gitignore", "*.log\n");
    work_dir
        .create_dir("sub")
        .write_file(".gitignore", "*.tmp\n");
    work_dir
        .run_jj(["file", "track", ".gitignore", "sub/.gitignore"])
        .success();

    work_dir.write_file("root.log", "ignored");
    work_dir.write_file("root.tmp", "untracked");
    work_dir.write_file("sub/kept.tmp", "ignored");
    work_dir.write_file("sub/removed.txt", "untracked");

    let output = work_dir.run_jj(["purge"]);
    insta::assert_snapshot!(output.normalize_backslash(), @"
    ------- stderr -------
    Removed root.tmp
    Removed sub/removed.txt
    Removed 2 files totaling 18.0B.
    [EOF]
    ");
    assert!(work_dir.root().join("root.log").exists());
    assert!(work_dir.root().join("sub/kept.tmp").exists());
    assert!(!work_dir.root().join("root.tmp").exists());
    assert!(!work_dir.root().join("sub/removed.txt").exists());
}

#[test]
fn test_purge_skips_nested_repo() {
    let test_env = TestEnvironment::default();
    test_env.add_config("snapshot.auto-track = 'glob:*.rs'");
    test_env.run_jj_in(".", ["git", "init", "repo"]).success();
    let work_dir = test_env.work_dir("repo");

    let nested = work_dir.create_dir("nested");
    nested.write_file(".git/HEAD", "ref: refs/heads/main\n");
    nested.write_file("file.txt", "nested");
    work_dir.write_file("untracked.txt", "untracked");

    let output = work_dir.run_jj(["purge"]);
    insta::assert_snapshot!(output.normalize_backslash(), @"
    ------- stderr -------
    Removed untracked.txt
    Removed 1 file totaling 9.0B.
    [EOF]
    ");
    assert!(work_dir.root().join("nested/file.txt").exists());
    assert!(work_dir.root().join("nested/.git/HEAD").exists());
    assert!(!work_dir.root().join("untracked.txt").exists());
}
