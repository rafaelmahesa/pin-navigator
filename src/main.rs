// Modules are wired into `main` in the entry-point step; until then their
// items are unreachable from the crate root.
#![allow(dead_code)]

mod app;
mod fsutil;
mod pins;
mod ui;

fn main() {}
