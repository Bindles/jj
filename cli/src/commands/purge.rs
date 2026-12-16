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

use std::io;
use std::io::Write as _;

use jj_lib::fileset::FilesetExpression;
use jj_lib::merged_tree::MergedTree;
use jj_lib::repo_path::RepoPath;
use jj_lib::settings::HumanByteSize;
use jj_lib::working_copy::PurgeOptions;
use jj_lib::working_copy::PurgeStats;
use tracing::instrument;

use crate::cli_util::CommandHelper;
use crate::cli_util::WorkspaceCommandHelper;
use crate::cli_util::print_snapshot_stats;
use crate::cli_util::print_unmatched_paths;
use crate::command_error::CommandError;
use crate::ui::Ui;

/// Delete untracked files from the working copy
///
/// The working copy is snapshotted before files are purged, so files that
/// should be tracked are not deleted. Files that are still untracked
/// afterwards are purged, including files that don't match the
/// `snapshot.auto-track` fileset.
///
/// By default, ignored files are left alone. Untracked files that match
/// `snapshot.auto-track` but are too large to be tracked automatically are
/// also left alone. Use `--ignored` or `--untracked-large-files` to purge
/// them too.
///
/// Directories that become empty after purging are removed as well. This
/// command permanently deletes files; it cannot be undone with `jj undo`.
#[derive(clap::Args, Clone, Debug)]
pub(crate) struct PurgeArgs {
    /// Only purge files matching these paths
    #[arg(value_name = "FILESETS", value_hint = clap::ValueHint::AnyPath)]
    paths: Vec<String>,

    /// Purge ignored files as well
    #[arg(long)]
    ignored: bool,

    /// Purge untracked files that match `snapshot.auto-track` but are too large
    /// to be tracked automatically
    #[arg(long)]
    untracked_large_files: bool,

    /// Show which files would be purged without deleting them
    #[arg(long)]
    dry_run: bool,
}

#[instrument(skip_all)]
pub(crate) async fn cmd_purge(
    ui: &mut Ui,
    command: &CommandHelper,
    args: &PurgeArgs,
) -> Result<(), CommandError> {
    let (mut workspace_command, mut snapshot_stats, _) =
        command.workspace_helper_with_stats(ui).await?;
    let fileset_expression = workspace_command.parse_file_patterns(ui, &args.paths)?;
    let matcher = fileset_expression.to_matcher();
    let wc_tree = workspace_command
        .get_wc_commit()
        .await?
        .map(|commit| commit.tree());
    let unmatched_paths =
        find_unmatched_explicit_paths(&workspace_command, &fileset_expression, wc_tree.as_ref())
            .await?;
    let auto_tracking_matcher = workspace_command.env().auto_tracking_matcher(ui)?;
    let options = PurgeOptions {
        base_ignores: workspace_command.base_ignores()?,
        matcher: matcher.as_ref(),
        auto_track_matcher: auto_tracking_matcher.as_ref(),
        max_new_file_size: workspace_command.env().max_new_file_size()?,
        include_ignored: args.ignored,
        include_untracked_large_files: args.untracked_large_files,
        dry_run: args.dry_run,
    };
    let (mut locked_ws, _wc_commit) = workspace_command.start_working_copy_mutation().await?;
    let op_id = locked_ws.locked_wc().old_operation_id().clone();
    let stats = locked_ws.locked_wc().purge(&options).await?;
    locked_ws.finish(op_id).await?;
    // Don't warn about untracked files that were just purged.
    for path in &stats.removed_paths {
        snapshot_stats.untracked_paths.remove(path);
    }
    print_snapshot_stats(ui, &snapshot_stats, workspace_command.path_converter())?;
    print_unmatched_paths(ui, &workspace_command, unmatched_paths)?;
    print_purge_stats(ui, &stats, &workspace_command, args.dry_run)?;
    Ok(())
}

/// Collects explicit path arguments that match neither a working copy entry
/// on disk nor a tracked tree entry.
async fn find_unmatched_explicit_paths<'a>(
    workspace_command: &WorkspaceCommandHelper,
    fileset_expression: &'a FilesetExpression,
    wc_tree: Option<&MergedTree>,
) -> Result<Vec<&'a RepoPath>, CommandError> {
    let workspace_root = workspace_command.workspace_root();
    let mut unmatched = Vec::new();
    for path in fileset_expression.explicit_paths() {
        let disk_path = path.to_fs_path_unchecked(workspace_root);
        if disk_path.symlink_metadata().is_ok() {
            continue;
        }
        if let Some(tree) = wc_tree
            && !tree.path_value(path).await?.is_absent()
        {
            continue;
        }
        unmatched.push(path);
    }
    Ok(unmatched)
}

fn print_purge_stats(
    ui: &Ui,
    stats: &PurgeStats,
    workspace_command: &WorkspaceCommandHelper,
    dry_run: bool,
) -> io::Result<()> {
    if stats.removed_paths.is_empty() {
        writeln!(ui.status(), "Nothing to purge.")?;
        return Ok(());
    }
    let verb = if dry_run { "Would remove" } else { "Removed" };
    for path in &stats.removed_paths {
        let ui_path = workspace_command.format_file_path(path);
        writeln!(ui.status(), "{verb} {ui_path}")?;
    }
    let num_files = stats.removed_paths.len();
    let files = if num_files == 1 {
        "1 file".to_owned()
    } else {
        format!("{num_files} files")
    };
    let size = HumanByteSize(stats.removed_bytes);
    writeln!(ui.status(), "{verb} {files} totaling {size}.")?;
    Ok(())
}
