# Third-party crates with a local fix

Copies of third-party crates that carry a fix Treasury needs before the crate that pulls them in
can move to a fixed version. Each one is the published crate (source and license only, without its
tests and benchmarks), with the fix marked by a `Treasury:` comment, and is wired in through
`[patch.crates-io]` in the root `Cargo.toml`. Remove the copy as soon as the dependency tree reaches
a fixed version.

There is no copy at the moment. The last one, glib 0.18.5 with the fix for GHSA-wrw7-89jp-8q8g,
left when Tauri 2.13 moved the Linux build to glib 0.22, which carries the fix.

For each copy, this file says why it exists, where the crate comes from in the tree, what was
changed, when to remove it and its license.
