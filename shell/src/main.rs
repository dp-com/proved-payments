#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cli;
mod core;
mod gui;
mod import;
mod store;
mod text;

use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (db, rest) = match args.as_slice() {
        [flag, path, rest @ ..] if flag == "--db" => (PathBuf::from(path), rest),
        rest => (PathBuf::from("proved_payments.db"), rest),
    };
    let rest: Vec<&str> = rest.iter().map(String::as_str).collect();
    let result = if rest.is_empty() { gui::run(&db) } else { cli::run(&db, &rest) };
    if let Err(message) = result {
        eprintln!("{message}");
        std::process::exit(1);
    }
}
