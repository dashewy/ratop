pub mod chat;
pub mod config;
pub mod sys;
pub mod todo;
use shellexpand;
use std::{fs, path::Path};

const DEF_CONFIG: &str = include_str!("../config.yaml");
const EMPTY_JSON: &str = include_str!("../todo.json");

pub fn to_gb(byte: u64) -> u64 {
    let factor = 1024 * 1024 * 1024;
    // integer division
    byte / factor
}

pub fn install() -> std::io::Result<()> {
    let dir = shellexpand::tilde("~/.ratop");
    fs::create_dir_all(dir.as_ref())?;

    println!("checking and creating relevant files");
    let config = shellexpand::tilde("~/.ratop/config.yaml");
    if !Path::new(config.as_ref()).exists() {
        println!("creating config.yaml");
        fs::write(config.as_ref(), DEF_CONFIG)?;
    }

    let todo = shellexpand::tilde("~/.ratop/todo.json");
    if !Path::new(todo.as_ref()).exists() {
        println!("creating todo.json");
        fs::write(todo.as_ref(), EMPTY_JSON)?;
    }

    Ok(())
}
