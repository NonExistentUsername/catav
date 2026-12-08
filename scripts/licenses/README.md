# Committed license texts

`third-party-notices.py` takes a crate's license texts from the crate's own package. A few
crates publish packages without any license file; for those the script reads the crate's
upstream files from `scripts/licenses/<crate-name>/` instead (and stops if neither place has
one). The files are the crates' own, copied unchanged from their repositories at the version
Catav builds (never a generic SPDX text: an MIT notice carries the project's own copyright line,
where it has one). The text was fetched once; nothing is fetched at build time.

| Crate (version) | Files | Source |
| --- | --- | --- |
| egui, ecolor, emath, epaint, egui-winit (0.35.0) | LICENSE-MIT, LICENSE-APACHE | https://github.com/emilk/egui/blob/0.35.0/LICENSE-MIT and https://github.com/emilk/egui/blob/0.35.0/LICENSE-APACHE (tag 0.35.0; one repository, so the same two files each) |
| accesskit (0.24.1) | LICENSE-MIT, LICENSE-APACHE | https://github.com/AccessKit/accesskit/blob/accesskit-v0.24.1/LICENSE-MIT and https://github.com/AccessKit/accesskit/blob/accesskit-v0.24.1/LICENSE-APACHE (tag accesskit-v0.24.1) |
| profiling (1.0.18) | LICENSE-MIT, LICENSE-APACHE | https://github.com/aclysma/profiling/blob/v1.0.16/LICENSE-MIT and https://github.com/aclysma/profiling/blob/v1.0.16/LICENSE-APACHE (the repository has no tag after v1.0.16; both files have not changed since 2020-11-25, before 1.0.0) |

When `cargo update` moves one of these crates and its package still ships no license file,
re-fetch the files at the new version and update this table.
