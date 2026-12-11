# Review: `ywntpz::vmlpzx` (mkdocs → Starlight migration)

## High: will break on the first deploy or release

- [x] **1. `/latest/FAQ` and `/latest/governance/GOVERNANCE/` will 404.**
  - Starlight's glob loader lowercases slugs to `faq/` and
    `governance/governance/`.
  - The deploy script `rm -rf`s the old `latest/`, GitHub Pages is
    case-sensitive, and there's no redirect (only `branches.astro` exists).
  - Hard-coded links that break:
    - `cli/src/commands/edit.rs:33` (`jj edit --help`):
      `https://docs.jj-vcs.dev/latest/FAQ#how-do-i-resume-working-on-an-existing-change`.
      It also renders on the docs' own CLI reference page via
      `cli/tests/cli-reference@.md.snap:1139`.
    - `README.md:200`: `https://docs.jj-vcs.dev/latest/FAQ`.
    - Any external link to either old URL.
  - All other `docs.jj-vcs.dev/latest/...#anchor` URLs in the source tree (53)
    resolve in the new build.
  - Fix options: redirect pages for `FAQ` and `governance/GOVERNANCE`, or a
    custom slug in the front matter, plus updating the in-repo links.

  **Resolution:**
  True for GitHub Pages, but our site is deployed on Netlify. That deployment
  already is case-insensitive and actually redirects everything to the lowercase
  site (after some initial weirdness, where uppercase paths aren't redirected
  yet... I don't 100% understand what's going on yet.) Either way, there
  probably already exist both versions of links out there and no links will be
  broken. In that case, I think it's fine to go with the lowercase links as the
  canonical ones.

  **Round 2:** Agreed; confirmed on the live site. Responses carry
  `x-nf-request-id` (Netlify) behind Cloudflare.
  - Uppercase paths get a 301 to lowercase: `/latest/FAQ/` →
    `/latest/faq/`, `/latest/Bookmarks/` → `/latest/bookmarks/`,
    `/starlight/governance/GOVERNANCE/` → `.../governance/governance/`.
  - Lowercase paths are served even where mike built uppercase directories:
    `/v0.48.0/faq/` and `/v0.40.0/faq/` both return 200.
  - Browsers keep the `#fragment` across a 301, so the deep link in `edit.rs`
    keeps working.

  Two small suggestions remain:
  - Change the two in-repo links to lowercase anyway (`cli/src/commands/edit.rs:33`,
    which also updates the CLI snapshot, and `README.md:200`). It's a
    two-line change, saves a redirect hop, and stops jj's own help text from
    depending on an undocumented Netlify behavior.
  - Nothing in the repo records that the site relies on this case folding.
    If hosting ever moves (back) to plain GitHub Pages, external `/FAQ` links
    break silently. Maybe mention it in `web/README.md`.

## Medium: regressions

- [ ] **9. Version switching degrades.**
  - New → old: `web/src/components/VersionSwitcher.astro:66-71` navigates to
    `${siteBase}${selectedVersion}/${pagePath}` with no existence check and
    drops the hash and query. For example `/latest/faq/` → `/v0.48.0/faq/`
    (mike built `FAQ/`), or any page that didn't exist in the old version, is
    a 404. There is no root `404.html` on gh-pages, so users get GitHub's
    generic 404.
  - Old → new: Material's version selector (in the bundle on gh-pages)
    fetches `sitemap.xml` from the target version to map the current path.
    Starlight produces only `sitemap-index.xml` and `sitemap-0.xml`, so the
    lookup fails and the user lands on the version root instead of the same
    page.
  - Fix options: have the switcher `HEAD`-check the target and fall back to
    the version root; emit a `sitemap.xml` (or copy `sitemap-0.xml` to that
    name) in the deploy script.

  **Round 2 (still open, deferred by author):** Netlify's case folding (see #1)
  takes care of the `faq` vs `FAQ` example: `/v0.48.0/faq/` returns 200. What
  remains is pages that don't exist in the target version (→ 404), the
  dropped hash, and the old → new path loss via `sitemap.xml`. Also note that
  Netlify serves no custom 404 page, since there's no root `404.html`.

- [ ] **10. CI no longer catches broken internal links.**
  - The old `ci.yml` ran `mkdocs build --strict`.
  - `web/plugins/remark-strip-md-extension.mjs` rewrites `.md` links without
    checking that the target exists. A test build with
    `[missing](does-not-exist.md)` and `[x](FAQ.md#nonexistent-anchor)` exited
    0 and emitted dead links.
  - Nothing is broken today: 0 broken internal links in the current build.
  - Fix: add `starlight-links-validator` or a similar check.

  **Round 2 (still open, deferred by author):** When you get to this, also
  look at R2-5 below: include and yaml-table failures are warnings only, so
  they'd pass CI just like broken links do.

- [ ] **R2-4. Local `npm run build` keeps serving stale included content.**
  Verified:
  - I changed `CHANGELOG.md` and rebuilt: the change was absent from
    `dist/changelog/index.html`.
  - I rebuilt with `--force`: the change was present.

  Cause: Astro caches rendered markdown in
  `web/node_modules/.astro/data-store.json`, keyed on the digest of the
  `docs/` stub file. It doesn't look at files pulled in by `::include` or
  `::yaml-table`. This affects `CHANGELOG.md`, changelog notes,
  `GOVERNANCE.md`, `git-command-table.yml`, the CLI snapshot after
  `cargo insta accept`, and `AI_POLICY.md`. The dev server likewise misses
  edits to included files until restarted.
  - Not affected: CI (fresh `npm ci`, no cache) and `docs-build-deploy`
    (uses `--force`).
  - The comment in `docs-build-deploy` gives the wrong reason for
    `--force`: "stale cache when building twice". A change of `--base`
    already invalidates the store through the config digest; the includes
    are what actually need `--force`.
  - Fix: `"build": "astro build --force"` in `web/package.json`, or teach
    the include plugins to register their files as dependencies.

- [ ] **R2-5. Include and yaml-table failures are silent.**
  - `web/plugins/remark-include-markdown.mjs:34,41-44,50-55` and
    `remark-yaml-table.mjs:31,38-55` only call `console.warn` on a missing
    file, missing attribute or bad YAML. The build exits 0 with an empty
    block.
  - A `start` marker that isn't found silently includes the *whole* file.
    For example, if clap ever changes the `# Command-Line Help for \`jj\``
    heading that `cli-reference.md` uses as `start`, the insta front matter
    renders as page text.
  - mkdocs' include-markdown errored on a missing file, and `--strict` turned
    other warnings into failures.
  - Fix: `throw` instead of `console.warn`.
  - Also: the header comment at line 8 says paths are relative to the markdown
    file, but they resolve against the `docs/` root.

### Low

- [ ] **R2-11. The Debian package ships a 99-byte stub instead of the governance
  text** (`cli/Cargo.toml:165-167`, `docs/*/*`). `docs/governance/GOVERNANCE.md`
  used to be a symlink to the real file and is now front matter plus
  `::include`. This is the same root cause as the `.mdx` Low item, but a real
  content loss.
- [ ] **R2-12. `.config/rumdl.toml` comments are stale.**
  - Line 15 says "Include both documentation sites"; there is only one now.
  - Line 18 excludes `**/docs/governance/GOVERNANCE.md` as a symlink; it's a
    regular file now.
- [ ] **R2-14. Dead code carried into `web/`** (older than the range, which
  only renamed the files).
  - `web/src/components/SocialIcons.astro` isn't referenced anywhere.
  - `rehype-slug`, `rehype-autolink-headings` and `marked` in
    `web/package.json` aren't imported anywhere.
  - `remark-gfm` is redundant, since Astro enables GFM by default.

### Round 2: checked and fine

- **Builds:** the Starlight build passes at every commit of the range.
- **Lint:** codespell and `uv lock --check` pass at the commits where they were
  run; rumdl (0.2.78 and 0.3.11) passes at every commit since the R2-2 fix.
- **Rendered content:** identical to round 1 apart from the accepted items
  (#5, #6).
- **CI checkout of gh-pages:** after a shallow fetch, `git checkout gh-pages`
  works: `origin/gh-pages` is updated and the DWIM branch is created. The live
  gh-pages tip was made exactly this way by the old starlight job.
- **Changelog restore:** `git restore CHANGELOG.md changelog/` can't fail
  under `set -e`.
- **What gets committed:** `git add "$site"` stages deletions, and nothing in
  the build output is ignored by gh-pages' `.gitignore` (247 of 247 files
  added).
- **Release tarball:** `mv "$archive" ..` puts it where the upload step looks.
- **Other CI and tooling:** `check-astro` replaces `check-mkdocs` in
  `required-checks`; no `paths:` filters reference mkdocs; dependabot points
  at `/web`.
- **Astro flags and options:** `--force` and `--outDir` (absolute, outside
  `web/`) are valid in Astro 7.4.13; `processedDirs` is a valid Starlight
  option.
- **Dev server:** watches `../docs` (but not included files, see R2-4).
- **Windows:** no path-separator issues in the plugins.
- **Repo-wide grep:** no `mkdocs`, `mike`, `MKDOCS_`, `pymdownx`, `web/docs`,
  or bare `contributing.md` / `install-and-setup.md` references remain, except
  the intentional `.gitignore` note and `pyproject.toml:41`.

## Low: lost features, polish and stale references

Round 2 statuses are given inline, as **Still valid**, **Fixed** or **Partly
fixed**.

- [ ] **Prerelease looks the same as latest.** The old `docs.yml` set
  `MKDOCS_SITE_NAME="Jujutsu docs (prerelease)"` and
  `MKDOCS_PRIMARY_COLOR="blue grey"`. There's no equivalent now; only the
  dropdown says "prerelease". Consider a banner or title suffix based on the
  base path or an environment variable.
- [ ] **Tabs no longer sync.** mkdocs had `content.tabs.link`, but there's no
  `syncKey` anywhere. The 5 Standard/Dynamic groups in
  `docs/install-and-setup.mdx` (around 269-339) and the groups in
  `contributing.mdx` no longer switch together.
- [ ] **Rebuilding an old release can't work as described.** Location:
  `contributing.mdx:703-711`. `jj new v1.33.1` drops the base-path edits, and
  every existing tag (v0.45.1 through v0.48.0) has the old mike-based
  `docs-build-deploy`. Also, `v1.33.1` is a made-up version.
  **Still valid** (now `:712-720`).
- [ ] **No `npm install` in the "build the entire website" steps.** Location:
  `contributing.mdx:687-693`. The script only runs `npm run build`; on a fresh
  clone that fails with `astro: not found`. **Still valid** (now around `:695-701`).
- [ ] **Wrong preview path.** `contributing.mdx:626-639` says "run while inside
  `web/`" and then `python -m http.server -d web/dist`, a path that doesn't
  exist from `web/`. `npm run preview` already exists. (`python` is often only
  `python3`, too.) **Still valid** (now `:633-648`).
- [x] **Version switcher location.** `contributing.mdx:208` says "top-left";
  it's now in the right side of the header (`ThemeVersionSelect.astro`).
  **Fixed:** it now says "top-right".
- [ ] **`flake.nix:110-115`.** The devShell comment still says "For building
  the documentation website" with `uv`, `python3`, `python3Packages.numpy`,
  and there's no `nodejs`. uv and python are still needed for the changelog
  tool and codespell; numpy isn't. `contributing.mdx:518-520` claims the
  devShell covers "any other recommendations in this guide". **Still valid.**
- [ ] **`versions.json` ordering.** The jq in `docs-build-deploy:64-71` always
  inserts at index 1, which assumes the first entry is `prerelease`.
  - A patch release on an older line (v0.48.1 after v0.49.0) is listed above
    v0.49.0, whereas mike sorts by `LooseVersion`.
  - Moving the `latest` alias to the backport isn't new; the old workflow also
    did it.
  - If `prerelease` isn't first or is missing, the first entry stays above the
    new latest.
  - **Still valid**, re-simulated on the live `versions.json`. A new release and
    a re-run of the same release are both correct; a re-run is byte-identical.
- [ ] **The release-only code path is never exercised before release day.**
  `docs.yml` still claims to act as a test for the release docs job, but the
  `jq`/`versions.json`/double-build branch only runs on release.
  **Still valid** (`docs.yml:13-14`).
- [ ] **No `concurrency:`** on `docs.yml` or the release docs job. A release
  plus the push to main both push gh-pages, and one fails non-fast-forward.
  mike had the same race, but the window is now longer because a release does
  two full Astro builds. **Still valid.**
- [ ] **`jj fix` / rumdl.** The `jj fix` config shown at `contributing.mdx:359`
  uses `patterns = ["glob:**/*.md"]`, so it skips the `.mdx` files, while
  `.config/rumdl.toml:17` includes `**/*.mdx`. **Still valid** (`:360`).
- [ ] **Static files no longer published.** `/config.toml`,
  `/git-command-table.yml`, `/images/LICENSE` (logo licence), and
  `/sitemap.xml` (replaced by `sitemap-index.xml` and `sitemap-0.xml`; see #9).
  `technical/types.svg` moved under `_astro/`. Nothing in the repo links to
  these URLs. **Still valid.** Also: the logo licence now sits only beside
  `docs/images/jj-logo.svg`, which isn't served (the served copy is
  `web/public/images/jj-logo.svg`).
- [ ] **Asides relabelled.** `!!! warning` now shows "Caution" and `!!! info`
  shows "Note". Cosmetic.
- [ ] **`.mdx` files.** `contributing.mdx` and `install-and-setup.mdx` no longer
  render as markdown on github.com (`{/* */}` comments and `<Tabs>` show as
  raw text), and the Debian `assets` (`cli/Cargo.toml:164-166`, `docs/*`) now
  ship `.mdx` sources. **Still valid**; see also R2-11 (GOVERNANCE stub).
- [ ] **Stale files and config:**
  - `pyproject.toml`:
    - Lines 1-2 say the dev group "sets up tools for building jj
      documentation".
    - `name = "jj-docs"`.
    - Line 44 suggests `--skip=./rendered-docs`.
    - The codespell `skip` doesn't include `web/dist`, so a bare
      `uv run codespell` after a build scans minified JS.
  - mise uses Node 24, CI uses Node 22.
  - `.config/mise.toml:4` points to the old `jj-vcs.github.io/jj` domain (older
    than this series; the anchor still exists).
  - The `starlight/` directory is still on gh-pages, still served and indexed
    with self canonicals. Delete it after the switch.
  - **Partly fixed.**
    - Fixed: the `pyproject.toml` header and name (now `jj-tools`).
    - Still open: `pyproject.toml:41` `--skip=./rendered-docs`; the codespell
      `skip` (`:44`) lacks `web/dist`; Node 24 (mise) vs 22 (CI);
      `.config/mise.toml:4` old domain.
    - The `starlight/` directory is now frozen, since `docs.yml` no longer
      deploys it.
- [ ] **Small cosmetic content diffs.**
  - In the CLI reference, `JJ_EMAIL=foo@bar.com` now gets autolinked as an
    email address (GFM autolink literal).
  - The `<summary>` in `config.md` ("Tips for using `diffedit3-ssh`") shows
    literal backticks. That was already the case with mkdocs.

## Checked and fine

- No leftover mkdocs syntax (`!!!`, `???`, `===`, `{: }`, `--8<--`, `{% %}`,
  emoji shortcodes, `markdown="1"`).
- All 27 asides render with titles; no early or late termination; only
  note/tip/caution/danger were produced.
- The 3 `<details>` blocks in `revsets.md` render their markdown.
- No MDX breakage; `{#id}` custom heading ids work via `remark-heading-id`.
- Frontmatter titles match the old h1s; no h1 is left in any body.
- Includes resolve: changelog, CLI reference, GOVERNANCE, and AI_POLICY with
  `headingOffset`.
- The git-command-table matches: 64 rows and the same code cells.
- The mermaid diagram (1 old, 1 new) and `types.svg` render.
- The sidebar contains exactly the same pages as the old mkdocs nav.
- No broken internal links (the `glossary#colocated-repos` hit works via
  `<a name>`).
- favicon, logo, pagefind search and the `branches` → `bookmarks` redirect all
  work under a versioned `--base`.
- `config-schema.json` is emitted at `<base>/config-schema.json`, JSON-equal to
  `cli/src/config-schema.json`.
- The old hand-maintained Starlight test copy had no manual fixes that the new
  tree lacks.
- About a dozen places render *better* than with mkdocs:
  - fenced code right after a paragraph (CLI reference diagrams, managed-config,
    revsets, templates);
  - markdown inside the config `<details>`;
  - `\<` in `releasing.md`;
  - consecutive testimonial blockquotes no longer merged;
  - the `<added> ... <removed>` example in `config.md`.
