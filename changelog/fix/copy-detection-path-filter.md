Path-restricted diffs no longer run copy and rename detection over the whole
commit. `jj diff --summary <file>` and similar commands now only detect copies
for the requested added files, and skip detection entirely when no added file
matches. [#10810](https://github.com/jj-vcs/jj/issues/10810)
