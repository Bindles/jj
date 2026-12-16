Add a new `jj purge` command that deletes untracked files from the working
copy. Ignored files are kept unless `--ignored` is given. Untracked files that
match `snapshot.auto-track` but are too large are kept unless
`--untracked-large-files` is given. Use `--dry-run` to list the files that
would be deleted. The command is also available under the hidden alias
`jj clean`. [#3154](https://github.com/jj-vcs/jj/issues/3154)
