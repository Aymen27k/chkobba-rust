use crate::audio::play_sound;
use crate::card::*;
use crate::cpu::{self, Difficulty};
use crate::engine::{self, *};
use crate::stats::{load_stats, save_stats};
use crate::ui;
use colored::*;
use itertools::Itertools;
use rand::prelude::*;
use strum::IntoEnumIterator;

pub fn run_singleplayer() {
    let mut keep_playing = true;
    let mut player_match_wins = 0;
    let mut cpu_match_wins = 0;
    let mut total_matches_played = 0;
    let mut current_dealer = pick_initial_dealer();
    // 2. ALL YOUR EXISTING GAME LOGIC GOES INSIDE HERE 👇
    while keep_playing {
        let mut deck = vec![];
        let mut rng: ThreadRng = rand::rng();
        let mut table: Vec<Card> = vec![];
        let mut player_hand: Vec<Card> = vec![];
        let mut cpu_hand: Vec<Card> = vec![];
        let mut player_won_cards: Vec<Card> = vec![];
        let mut cpu_won_cards: Vec<Card> = vec![];
        let mut game_over = false;
        let mut last_capture: Option<engine::GameEntity> = None;
        let mut player_chkobbas = 0;
        let mut cpu_chkobbas = 0;
        let mut round_number = 0;
        let mut game_stats = load_stats();
        let win_rate = game_stats.win_percentage();

        // Load historical stats from JSON file
        if game_stats.total_games > 0 {
            println!("💾 Historical Stats Loaded! Total Matches Played: {}, Player Wins: {}, CPU Wins: {}", 
                    game_stats.total_games, game_stats.player_wins, game_stats.cpu_wins);
            println!("🏆 Player Win Percentage: {:.1}%", win_rate);
            if win_rate >= 60.0 {
                println!("{}", "🔥 Status: Absolute Chkobba Legend! The CPU fears you. 🔥".green());
            } else if win_rate >= 50.0 {
                println!("{}", "📈 Status: Holding your ground! You're beating the machine.".cyan());
            } else {
                println!("{}", "📉 Status: The CPU is dominating you. Time to lock in! 🤖".red());
            }
        } else {
            println!("💾 No historical stats found. Starting fresh!");
        }

        // 🤖 DYNAMIC DIFFICULTY ADJUSTMENT (DDA)
        let display_win_rate = (win_rate * 10.0).round() / 10.0;
        let current_difficulty = if game_stats.total_games >= 5 && display_win_rate >= 65.0 {
            Difficulty::Hard
        } else {
            Difficulty::Easy
        };

        println!("Starting Chkobba on {:?} mode!", current_difficulty);

        if total_matches_played == 0 {
            println!(
                "\n🎲 The RNG gods have spoken! {} will deal first!", 
                match current_dealer {
                    engine::GameEntity::Player => "👤 You (Player)",
                    engine::GameEntity::Cpu => "🤖 CPU"
                }
            );
        } else {
            println!(
                "\n👑 Match {}: {} is the Dealer!", 
                total_matches_played + 1,
                match current_dealer {
                    engine::GameEntity::Player => "👤 Player",
                    engine::GameEntity::Cpu => "🤖 CPU"
                }
            );
        }
            
        for s in Suit::iter() {
            for r in Rank::iter() {
                let new_card = Card { suit: s, rank: r };
                deck.push(new_card);
            }
        }

        play_sound(SHUFFLE_SOUND);
        deck.shuffle(&mut rng);

        while !game_over {
            let mut round_over = false;
            println!("Deck : {:?}", &deck.len());

            if round_number == 0 {
                let mut drawn_list = draw_cards(&mut deck, 1);
                let first_card = drawn_list.remove(0); 
                let mut keep_card = false;

                match current_dealer {
                    engine::GameEntity::Cpu => {
                        println!("The cut card drawn is: {}", first_card.format_card());
                        loop {
                            println!("Do you want to keep this card in your hand? (y/n)");
                            let mut input = String::new();
                            std::io::stdin().read_line(&mut input).unwrap();
                            let trimmed = input.trim().to_lowercase();

                            if trimmed == "y" {
                                keep_card = true;
                                break;
                            } else if trimmed == "n" {
                                keep_card = false;
                                break;
                            } else {
                                println!("❌ Invalid input. Please enter exactly 'y' or 'n'.");
                            }
                        }
                    }
                    engine::GameEntity::Player => {
                        if cpu::evaluate_blind_cut_card(&first_card) {
                            println!("🤖 CPU cuts a card, smiles, and slips it secretly into its hand!");
                            keep_card = true;
                        } else {
                            println!("🤖 CPU decides: No thanks, put it on the table.");
                            keep_card = false;
                        }
                    }
                }

                if keep_card {
                    if current_dealer == engine::GameEntity::Cpu {
                        player_hand.push(first_card);
                    } else {
                        cpu_hand.push(first_card);
                    }
                    table = draw_cards(&mut deck, 4);
                } else {
                    println!("The card goes face up on the table: {}", first_card.format_card());
                    table.push(first_card);
                    table.extend(draw_cards(&mut deck, 3));
                }
            }

            if player_hand.is_empty() {
                player_hand = draw_cards(&mut deck, 3);
            } else {
                let extra_cards = draw_cards(&mut deck, 2);
                player_hand.extend(extra_cards);
            }
            if cpu_hand.is_empty() {
                cpu_hand = draw_cards(&mut deck, 3);
            } else {
                let extra_cards = draw_cards(&mut deck, 2);
                cpu_hand.extend(extra_cards);      
            }    
            
            round_number += 1;
            println!("\n{}", format!("--- ROUND {} ---", round_number).blue().bold());

            let mut current_turn = if current_dealer == engine::GameEntity::Player {
                engine::GameEntity::Cpu
            } else {
                engine::GameEntity::Player
            };

            while !round_over {        
                let display_table = table.iter().map(|card| card.format_card()).join(" ");
                println!("We have on the table: {}", display_table);
                println!("{}","=======================================================".dimmed());
                
                match current_turn {
                    engine::GameEntity::Player => {
                        if !player_hand.is_empty() {
                            println!("{}", "--- PLAYER TURN ---".green().bold());
                            
                            let real_index = if player_hand.len() == 1 && table.is_empty() {
                                println!("\n[Auto-Play] Table is empty! Automatically dropping your last card.");
                                0
                            } else {
                                ui::select_card_with_arrows(&player_hand)
                            };

                            let dropped_card = player_hand.remove(real_index);
                            let (captured, _) = process_turn(dropped_card, &mut table, &mut player_won_cards, "Player", true, None);
                            
                            if captured {
                                last_capture = Some(engine::GameEntity::Player);
                                play_random_capture_sound(&mut rng);
                                if table.is_empty() {
                                    println!("{}", "💥 Chkobba! Player cleared the table and gets a bonus point! 💥".yellow().bold().on_black());
                                    player_chkobbas += 1;
                                    play_sound(NICE_CHKOBBA_SOUND);
                                }
                            }
                        }
                        println!("{}","=======================================================".dimmed());
                        current_turn = engine::GameEntity::Cpu;
                    }
                    engine::GameEntity::Cpu => {
                        if !cpu_hand.is_empty() {
                            println!("{}","--- CPU TURN ---".yellow().bold());
                            
                            let (best_move_index, cpu_capture) = cpu::choose_best_move(&cpu_hand, &table, current_difficulty);
                            let cpu_dropped_card = cpu_hand.remove(best_move_index);
                            println!("CPU decides to play: {}", cpu_dropped_card.format_card());
                            
                            let cpu_indices = cpu_capture.map(|cap| cap.to_indices());
                            let (captured, _)= process_turn(cpu_dropped_card, &mut table, &mut cpu_won_cards, "CPU", false, cpu_indices);
                            if captured {
                                last_capture = Some(engine::GameEntity::Cpu);
                                play_random_capture_sound(&mut rng);
                                if table.is_empty() {
                                    println!("{}", "💥 Chkobba! CPU cleared the table and gets a bonus point! 💥".yellow().bold().on_black());
                                    cpu_chkobbas += 1;
                                    play_sound(TABLE_SLAM_SOUND);
                                }
                            }
                        }
                        println!("{}","=======================================================".dimmed());
                        current_turn = engine::GameEntity::Player;
                    }
                }

                if player_hand.is_empty() && cpu_hand.is_empty() {
                    round_over = true;
                    println!("\nBoth players are out of cards! Round Over!");
                }
            }

            if deck.is_empty() {
                if !table.is_empty() {
                    println!("\n🧹 --- FINAL TABLE SWEEP ---");
                    println!("The remaining {} card(s) on the table go to the last capturer!", table.len());
                    play_sound(SWEEP_SOUND);

                    match last_capture {
                        Some(engine::GameEntity::Player) => {
                            println!("{} gets the final sweep!", "Player".green().bold());
                            player_won_cards.append(&mut table);
                        }
                        Some(engine::GameEntity::Cpu) => {
                            println!("{} gets the final sweep!", "CPU".red().bold());
                            cpu_won_cards.append(&mut table);
                        }
                        None => {
                            println!("{}", "No one made a single capture all game! The remaining cards are discarded.".dimmed());
                        }
                    }
                }

                let player_stats = calculate_pile_stats(&player_won_cards);
                let cpu_stats = calculate_pile_stats(&cpu_won_cards);

                let mut player_final_score = player_chkobbas;
                let mut cpu_final_score = cpu_chkobbas;

                println!("{}","\n=============================".red());
                println!("{}","    FINAL CHKOBBA SCOREBOARD  ".white().on_red().bold());
                println!("{}","=============================".red());

                if player_stats.total_cards > cpu_stats.total_cards {
                    player_final_score += 1;
                    let text = format!("🃏 Kārṭa: +1 Point to Player ({})", player_stats.total_cards).green().bold().to_string();
                    println!("{}", text);
                } else if cpu_stats.total_cards > player_stats.total_cards {
                    cpu_final_score += 1;
                    let text = format!("🃏 Kārṭa: +1 Point to CPU ({})", cpu_stats.total_cards).red().bold().to_string();
                    println!("{}", text);
                } else {
                    println!("{}", "🃏 Kārṭa: Tie at 20-20! (0 points awarded)".dimmed());
                }

                if player_stats.diamond_count > cpu_stats.diamond_count {
                    player_final_score += 1;
                    let text = format!("♦️ Dīnārī: +1 Point to Player ({})", player_stats.diamond_count).green().bold().to_string();
                    println!("{}", text);
                } else if cpu_stats.diamond_count > player_stats.diamond_count {
                    cpu_final_score += 1;
                    let text = format!("♦️ Dīnārī: +1 Point to CPU ({})", cpu_stats.diamond_count).red().bold().to_string();
                    println!("{}", text);
                } else {
                    println!("{}", "♦️ Dīnārī: Tie at 5-5! (0 points awarded)".dimmed());
                }

                if player_stats.has_haya {
                    player_final_score += 1;
                    let text = format!("✨ Sab‘a l-ḥayya (7♦️): +1 Point to Player!").green().bold().to_string();
                    println!("{}", text);
                } else if cpu_stats.has_haya {
                    cpu_final_score += 1;
                    let text = format!("✨ Sab‘a l-ḥayya (7♦️): +1 Point to CPU!").red().bold().to_string();
                    println!("{}", text);
                }

                if player_stats.sevens_count > cpu_stats.sevens_count {
                    player_final_score += 1;
                    let text = format!("🔥 Barmīla (Most 7s): +1 Point to Player ({})", player_stats.sevens_count).green().bold().to_string();
                    println!("{}", text);
                } else if cpu_stats.sevens_count > player_stats.sevens_count {
                    cpu_final_score += 1;
                    let text = format!("🔥 Barmīla (Most 7s): +1 Point to CPU ({})", cpu_stats.sevens_count).red().bold().to_string();
                    println!("{}", text);
                } else {
                    if player_stats.sixes_count > cpu_stats.sixes_count {
                        player_final_score += 1;
                        let text = format!("🔥 Barmīla (Tie broken by Sixes): +1 Point to Player!").green().bold().to_string();
                        println!("{}", text);
                    } else if cpu_stats.sixes_count > player_stats.sixes_count {
                        cpu_final_score += 1;
                        let text = format!("🔥 Barmīla (Tie broken by Sixes): +1 Point to CPU!").red().bold().to_string();
                        println!("{}", text);
                    } else {
                        println!("{}","🔥 Barmīla: Complete Tie! (0 points awarded)".dimmed());
                    }
                }

                println!("-----------------------------");
                println!("Bonus Chkobbas during game: Player: {}, CPU: {}", player_chkobbas, cpu_chkobbas);
                println!("-----------------------------");
                println!("🏆 FINAL MATCH SCORE 🏆");

                if player_final_score > cpu_final_score {
                    let p_block = format!(" PLAYER: {} Points ", player_final_score).green().bold().on_white().to_string();
                    let c_block = format!("CPU: {} Points", cpu_final_score).dimmed().to_string();
                    game_stats.player_wins += 1;
                    player_match_wins += 1;
                    play_sound(VICTORY_SOUND);
                    println!("{} | {}", p_block, c_block);
                } else if cpu_final_score > player_final_score {
                    let p_block = format!("PLAYER: {} Points", player_final_score).dimmed().to_string();
                    let c_block = format!(" CPU: {} Points ", cpu_final_score).red().bold().on_white().to_string();
                    game_stats.cpu_wins += 1;
                    cpu_match_wins += 1;
                    play_sound(LOSS_SOUND);
                    println!("{} | {}", p_block, c_block);
                } else {
                    let p_block = format!("PLAYER: {} Points", player_final_score).yellow().to_string();
                    let c_block = format!("CPU: {} Points", cpu_final_score).yellow().to_string();
                    println!("{} | {}", p_block, c_block);
                }

                game_stats.total_games += 1;
                total_matches_played += 1;
                current_dealer = if current_dealer == engine::GameEntity::Player {
                    engine::GameEntity::Cpu
                } else {
                    engine::GameEntity::Player
                };

                println!("=============================");
                println!("Deck is empty! Game Over!");

                if let Err(e) = save_stats(&game_stats) {
                    eprintln!("Warning: Failed to save stats to disk: {}", e);
                } else {
                    println!("{}", "💾 Historical leaderboard updated securely! 💾".dimmed());
                }

                game_over = true;
            }
        }

        loop {
            println!("\n🔄 Do you want to play another match? (y/n)");
            let mut response = String::new();
            std::io::stdin().read_line(&mut response).unwrap();
            let trimmed = response.trim().to_lowercase();

            if trimmed == "y" {
                println!("\nShuffling the deck for a new match... Let's go! 🃏");
                break; 
            } else if trimmed == "n" {
                println!("\nThanks for playing Chkobba! See you next time! 👋✨");
                keep_playing = false; 
                break; 
            } else {
                println!("❌ Invalid input. Please enter exactly 'y' or 'n'.");
            }
        }
    }

    // Session Overview (displayed after user exits the match loop)
    println!("\n{}", "=================================".yellow().bold());
    println!("{}", "       SESSION OVERVIEW          ".white().on_yellow().bold());
    println!("{}", "=================================".yellow().bold());
    println!("Total Matches Played: {}", total_matches_played);
    println!("🏆 Player Match Victories: {}", player_match_wins.to_string().green().bold());
    println!("🤖 CPU Match Victories:    {}", cpu_match_wins.to_string().red().bold());
    
    if player_match_wins > cpu_match_wins {
        println!("\n👑 Final Verdict: You dominated the CPU today! Great games!");
    } else if cpu_match_wins > player_match_wins {
        println!("\n🦾 Final Verdict: The machine won this round. Better luck next time!");
    } else {
        println!("\n🤝 Final Verdict: A perfect stalemate! An honorable draw.");
    }
    println!("=================================\n");
}
