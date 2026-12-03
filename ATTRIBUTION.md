# Attribution

Upstream names appear in this file, `NOTICE`, `THIRD-PARTY-LICENSES.txt` and the licence texts to
satisfy legal notice requirements. They are deliberately absent from code, UI strings and docs.

## Derived source code

| Path in this repository | Source | Licence | Changes made |
|---|---|---|---|
| `vendor/brep-profile/` | SolidCraft `crates/profile` (https://github.com/tangency-labs/solidcraft) | MIT OR Apache-2.0 | Package renamed, crate identifiers renamed, descriptions rewritten |
| `vendor/brep-geom/` | SolidCraft `crates/geom` | MIT OR Apache-2.0 | Package renamed, crate identifiers renamed |
| `vendor/brep-step/` | SolidCraft `crates/step` | MIT OR Apache-2.0 | Package renamed, crate identifiers renamed |
| `vendor/brep-smlib/` | SolidCraft `crates/smlib` | MIT OR Apache-2.0 | Package renamed, crate identifiers renamed |
| `vendor/brep-kernel/` | SolidCraft `crates/kernel` | MIT OR Apache-2.0 | Package renamed, crate identifiers renamed; unused feature modules retained but not exposed |
| `vendor/solidcore-record/` | SolidCore `crates/solidcore-record` (https://github.com/tangency-labs/solidcore) | Apache-2.0 | Manifest rewritten for this workspace; source unchanged |
| `vendor/solidcore/` | SolidCore `crates/solidcore` | Apache-2.0 | Manifest rewritten for this workspace; provenance comments reworded |

SolidCore is a pure-Rust port of the SMLib / SM_API components of USD BRep
(https://github.com/NVIDIA-Omniverse/usd-brep), Apache-2.0. USD BRep is
Copyright (c) 2020-2026 NVIDIA CORPORATION & AFFILIATES.

## Original code

`apps/desktop/` and `crates/{brep,model,features,report,view}/` are original to this repository:
the feature classifier was ported and adapted, the document and batch-analysis layers were
rewritten, and the viewport, charts and desktop shell are new. Licensed MIT OR Apache-2.0.

## Assets

No third-party images, icons, fonts, audio or model assets are bundled. All UI drawing is done in
code with egui shapes and is original work. `assets/locales/zh-CN.json` is an original string
catalog for translators.

## Trademarks

STEP and STL are file-format names. All product and company names are used only to describe
provenance and compatibility. This project is independent and is not affiliated with, sponsored
by or endorsed by any CAD vendor.
