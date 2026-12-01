mod audio;
mod card;
mod cpu;
mod engine;
mod multiplayer;
mod singleplayer;
mod stats;
mod ui;

use colored::*;

fn main() {
    println!("{}", "=================================".red());
    println!("{}", "       WELCOME TO CHKOBBA!       ".yellow().bold().on_red());
    println!("{}", "=================================".red());

    loop {
        match ui::show_main_menu() {
            ui::GameMode::VsCpu => {
                singleplayer::run_singleplayer();
            }
            ui::GameMode::MultiplayerLan => match ui::show_lan_menu() {
                ui::LanChoice::HostGame => {
                    multiplayer::run_host_server();
                }
                ui::LanChoice::JoinGame => {
                    multiplayer::run_client_connect();
                }
                ui::LanChoice::Back => {
                    println!("Returning to main menu...");
                    continue;
                }
            },
            ui::GameMode::Quit => {
                println!("\nGoodbye!");
                std::process::exit(0);
            }
        }
    }
}