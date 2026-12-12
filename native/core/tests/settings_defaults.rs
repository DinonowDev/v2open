mod common;
use common::core_harness::*;

#[test]
fn fresh_install_defaults_to_english() {
    let (mut core, dir) = open_core();
    let st = state(&mut core);
    assert_eq!(st["settings"]["language"], "en");
    cleanup(&dir);
}
