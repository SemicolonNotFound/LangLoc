// Desktop entry point; Android and iOS start from lib.rs.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    langloc_lib::run()
}
