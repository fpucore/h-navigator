use std::env;
use std::os::unix::process::CommandExt;
use std::process::Command;

fn main() {
    let home = env::var("HOME").expect("HOME environment variable not set");
    let target = format!("{home}/.hwm/scripts/h_navigator");

    let err = Command::new(&target)
        .args(env::args().skip(1))
        .exec();

    eprintln!("Failed to execute {target}: {err}");
    std::process::exit(1);
}