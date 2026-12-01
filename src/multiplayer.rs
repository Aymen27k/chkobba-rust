// src/multiplayer.rs
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::net::{TcpListener, TcpStream};
use std::io::{self, Read, Write};
use crate::card::{Rank, Suit, Card};
use crate::*;
use crate::engine::{calculate_pile_stats, draw_cards, find_all_captures, process_turn};
use rand::prelude::*;
use strum::IntoEnumIterator;

enum GameEntity {
    Host,
    Guest
}
fn pick_initial_dealer() -> GameEntity {
    let mut rng = rand::rng();
    let roll = rng.random_bool(0.5);

    if roll {
        GameEntity::Host
    } else {
        GameEntity::Guest
    }
}

pub fn local_lan_ip() -> IpAddr {
    UdpSocket::bind("0.0.0.0:0")
        .and_then(|socket| {
            socket.connect("8.8.8.8:80")?;
            socket.local_addr().map(|addr| addr.ip())
        })
        .unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED))
}
fn send_state_to_guest(stream: &mut TcpStream, guest_hand: &[Card], table: &[Card], info_msg: &str, turn_owner: &str) {
    let guest_str = guest_hand.iter()
        .map(|c| c.format_card())
        .collect::<Vec<_>>()
        .join(",");

    let table_str = table.iter()
        .map(|c| c.format_card())
        .collect::<Vec<_>>()
        .join(",");

    // Your original 4 positional arguments for standard turns
    let msg = format!("DEAL:{}|TABLE:{}|INFO:{}|TURN:{}\n", guest_str, table_str, info_msg, turn_owner);
    stream.write_all(msg.as_bytes()).unwrap();
}

fn send_choice_request_to_guest(
    stream: &mut TcpStream, 
    guest_hand: &[Card], 
    table: &[Card], 
    prompt_msg: &str, 
    options: &[String], 
    turn_owner: &str
) {
    let guest_str = guest_hand.iter().map(|c| c.format_card()).collect::<Vec<_>>().join(",");
    let table_str = table.iter().map(|c| c.format_card()).collect::<Vec<_>>().join(",");
    let options_str = options.join("::");

    // This one correctly has 5 arguments for 5 placeholders!
    let msg = format!("DEAL:{}|TABLE:{}|INFO:{}|CHOICE_REQ:{}|TURN:{}\n", guest_str, table_str, prompt_msg, options_str, turn_owner);
    stream.write_all(msg.as_bytes()).unwrap();
}


pub fn run_host_server() {
    let lan_ip = local_lan_ip();
    println!("📡 Starting server on 0.0.0.0:7878 (Tell Player 2 to connect to: {lan_ip})...");
    let listener = TcpListener::bind("0.0.0.0:7878").expect("Failed to bind port");

    println!("⏳ Waiting for player 2 to connect...");
    match listener.accept() {
        Ok((mut stream, addr)) => {
            println!("🎉 Success! Connected to player at {}", addr);

            let mut game_over = false;
            let mut total_matches_played = 0;
            let mut current_dealer = pick_initial_dealer();
            let mut round_number = 0;
            let mut action_log = String::new();
            let mut last_capture: Option<GameEntity> = None;
            let mut deck = vec![];
            let mut rng = rand::rng();
            let mut host_won_cards: Vec<Card> = Vec::new();
            let mut guest_won_cards: Vec<Card> = Vec::new();
            let mut player_host_chkobbas = 0;
            let mut player_guest_chkobbas = 0;

            for s in Suit::iter() {
                for r in Rank::iter() {
                    deck.push(Card { suit: s, rank: r });
                }
            }
            deck.shuffle(&mut rng);

            let mut table = draw_cards(&mut deck, 4);

            let info_msg = if total_matches_played == 0 {
                format!(
                    "The RNG gods have spoken! {} will deal first!",
                    match current_dealer {
                        GameEntity::Host => "👤 Player 1",
                        GameEntity::Guest => "👤 Player 2",
                    }
                )
            } else {
                format!(
                    "Match {}: {} is the Dealer!",
                    total_matches_played + 1,
                    match current_dealer {
                        GameEntity::Host => "👤 Player 1",
                        GameEntity::Guest => "👤 Player 2",
                    }
                )
            };

            println!("\n🎲 {}", info_msg);

            let mut host_hand = draw_cards(&mut deck, 3);
            let mut guest_hand = draw_cards(&mut deck, 3);

            println!("🃏 Dealt initial cards to guest and placed 4 cards on the table!");

            let mut current_turn = match current_dealer {
                GameEntity::Host => GameEntity::Guest,
                GameEntity::Guest => GameEntity::Host,
            };

            // 🌟 INITIAL SYNC: Send the very first packet before the loop starts
            // so whoever goes first gets their hand/table and knows it's their turn!
            let initial_turn_owner = match current_turn {
                GameEntity::Host => "HOST",
                GameEntity::Guest => "GUEST",
            };

            let initial_info = format!("{}\n--- ROUND 1 ---", info_msg);

            send_state_to_guest(&mut stream, &guest_hand, &table, &initial_info, initial_turn_owner);

            // 5. --- THE TURN LOOP BEGINS HERE ---
            while !game_over {
                
                // Tracking round number
                round_number += 1;
                let round_msg = format!("{}\n--- ROUND {} --- (New cards dealt!)", action_log, round_number);
                println!("\n{}", format!("--- ROUND {} ---", round_number).blue().bold());

                // Check if both players ran out of cards -> Redeal!
                if host_hand.is_empty() && guest_hand.is_empty() {
                    if deck.is_empty() {
                        println!("🏁 Deck is empty and hands are empty! Game Over.");
                        game_over = true;
                        break;
                    } else {
                        // Redeal 3 new cards
                        host_hand = draw_cards(&mut deck, 3);
                        guest_hand = draw_cards(&mut deck, 3);
                        

                        // 🎯 SEND THE NEW CARDS & ROUND INFO TO THE GUEST HERE!
                        let turn_owner_str = match current_turn {
                            GameEntity::Host => "HOST",
                            GameEntity::Guest => "GUEST",
                        };
                        send_state_to_guest(&mut stream, &guest_hand, &table, &round_msg, turn_owner_str);
                    }
                }

                let mut round_over = false;

                while !round_over {
                    let table_display = table.iter().map(|c| c.format_card()).collect::<Vec<_>>().join(" ");
                    println!("Table cards: [{}]", table_display);
                    println!("{}","=======================================================".dimmed());

                    match current_turn {
                        GameEntity::Host => {
                            println!("\n--- YOUR TURN (HOST) ---");
                            
                            let host_display = host_hand.iter().map(|c| c.format_card()).collect::<Vec<_>>().join(" ");
                            println!("Your hand: [{}]", host_display);

                            let chosen_index = crate::ui::select_card_with_arrows(&host_hand);
                            let played_card = host_hand.remove(chosen_index);
                            
                            let (_captured, mut log) = process_turn(
                                played_card,
                                &mut table,
                                &mut host_won_cards,
                                "Player 1 (Host)",
                                true,
                                None,
                            );
                            if _captured {
                                last_capture = Some(GameEntity::Host);
                                if table.is_empty() {
                                    let chkobba_msg = " 💥 Chkobba! Host cleared the table for a bonus point! 💥";
                                    println!("{}", "💥 Chkobba! Player (Host) cleared the table and gets a bonus point! 💥".yellow().bold().on_black());
                                    log.push_str(chkobba_msg);
                                    player_host_chkobbas += 1;
                                }
                            }

                            

                            action_log = log;
                            

                            // Switch turn to guest locally
                            current_turn = GameEntity::Guest;

                            // 🎯 END OF HOST TURN: Send action log + hand/table + hand over to GUEST
                            if !host_hand.is_empty() || !guest_hand.is_empty() {
                                send_state_to_guest(&mut stream, &guest_hand, &table, &action_log, "GUEST");
                            }
                        }
                        GameEntity::Guest => {
                            println!("\n--- WAITING FOR GUEST'S MOVE ---");

                            let mut buffer = [0; 512];
                            let bytes_read = match stream.read(&mut buffer) {
                                Ok(0) => {
                                    println!("❌ Guest disconnected.");
                                    return;
                                }
                                Ok(n) => n,
                                Err(_) => return,
                            };

                            let msg_str = String::from_utf8_lossy(&buffer[..bytes_read]);

                            // 1. Guest sent a card play
                            if let Some(play_part) = msg_str.trim().split('|').find(|s| s.starts_with("PLAY:")) {
                                let index_str = play_part.strip_prefix("PLAY:").unwrap();
                                if let Ok(chosen_index) = index_str.parse::<usize>() {
                                    if chosen_index < guest_hand.len() {
                                        let played_card = guest_hand.remove(chosen_index);
                                        let target = played_card.rank.value();
                                        let captures = find_all_captures(&table, target);

                                        // Check if this requires a multi-choice menu (more than 1 capture, and not just single cards)
                                        let single_card_captures: Vec<Vec<usize>> = captures
                                        .iter()
                                        .filter(|c| c.len() == 1)
                                        .cloned()
                                        .collect();

                                    let chosen_indices = if single_card_captures.len() == 1 {
                                        // 1. MANDATORY DIRECT MATCH: Overrides any sum combos, no UI menu!
                                        Some(single_card_captures[0].clone())
                                    } else if captures.len() > 1 {
                                        // 2. MULTIPLE SUM COMBINATIONS: Prompt Guest for choice
                                        let option_strings: Vec<String> = captures.iter().map(|combo| {
                                            combo.iter().map(|&idx| table[idx].format_card()).collect::<Vec<_>>().join(" + ")
                                        }).collect();
                                        
                                        let prompt = format!("Multiple captures for {}!", played_card.format_card());
                                        send_choice_request_to_guest(
                                            &mut stream, 
                                            &guest_hand, 
                                            &table, 
                                            &prompt, 
                                            &option_strings, 
                                            "GUEST"
                                        );

                                        let mut resp_buffer = [0; 512];
                                        let resp_bytes = stream.read(&mut resp_buffer).unwrap();
                                        let resp_str = String::from_utf8_lossy(&resp_buffer[..resp_bytes]);

                                        let mut parsed_choice_idx = 0;
                                        if let Some(resp_part) = resp_str.trim().split('|').find(|s| s.starts_with("CHOICE_RESP:")) {
                                            if let Ok(idx) = resp_part.strip_prefix("CHOICE_RESP:").unwrap().parse::<usize>() {
                                                if idx < captures.len() {
                                                    parsed_choice_idx = idx;
                                                }
                                            }
                                        }

                                        let mut indices = captures[parsed_choice_idx].clone();
                                        indices.sort_by(|a, b| b.cmp(a));
                                        Some(indices)
                                    } else if captures.len() == 1 {
                                        // 3. ONLY ONE SUM COMBINATION: Auto-consume it
                                        let mut indices = captures[0].clone();
                                        indices.sort_by(|a, b| b.cmp(a));
                                        Some(indices)
                                    } else {
                                        // 4. NO MATCH: Drop card to table
                                        None
                                    };


                                        // 2. Now run process_turn with either the resolved choice or standard logic
                                        let (_captured, mut log) = process_turn(
                                            played_card,
                                            &mut table,
                                            &mut guest_won_cards,
                                            "Player 2 (Guest)",
                                            false, // Pass false so process_turn uses our `chosen_indices` via the CPU/index path without opening a local terminal UI!
                                            chosen_indices,
                                        );

                                        if _captured {
                                            last_capture = Some(GameEntity::Guest);
                                            if table.is_empty() {
                                                let chkobba_msg = " 💥 Chkobba! Guest cleared the table for a bonus point! 💥";
                                                println!("{}", "💥 Chkobba! Player (Guest) cleared the table and gets a bonus point! 💥".yellow().bold().on_black());
                                                log.push_str(chkobba_msg);
                                                player_guest_chkobbas += 1;
                                            }
                                        }
                                        action_log = log;
                                    }
                                }
                            }

                            current_turn = GameEntity::Host;

                            if !host_hand.is_empty() || !guest_hand.is_empty() {
                                send_state_to_guest(&mut stream, &guest_hand, &table, &action_log, "HOST");
                            }
                        }
                    }
                    if host_hand.is_empty() && guest_hand.is_empty() {
                        round_over = true;
                        println!("\nBoth players are out of cards! Round Over!");
                    }
                }
                if deck.is_empty() {
                    if !table.is_empty() {
                        println!("\n🧹 --- FINAL TABLE SWEEP ---");
                        println!("The remaining {} card(s) on the table go to the last capturer!", table.len());


                        match last_capture {
                            Some(GameEntity::Host) => {
                                println!("{} gets the final sweep!", "Player (Host)".green().bold());
                                host_won_cards.append(&mut table);
                            }
                            Some(GameEntity::Guest) => {
                                println!("{} gets the final sweep!", "Player (Guest)".red().bold());
                                guest_won_cards.append(&mut table);
                            }
                            None => {
                                println!("{}", "No one made a single capture all game! The remaining cards are discarded.".dimmed());
                            }
                        }
                    }
                    let player_host_stats = calculate_pile_stats(&host_won_cards);
                    let player_guest_stats = calculate_pile_stats(&guest_won_cards);

                    let mut player_host_final_score = player_host_chkobbas;
                    let mut player_guest_final_score = player_guest_chkobbas;
                    println!("{}","\n=============================".red());
                        println!("{}","    FINAL CHKOBBA SCOREBOARD  ".white().on_red().bold());
                        println!("{}","=============================".red());

                        if player_host_stats.total_cards > player_guest_stats.total_cards {
                            player_host_final_score += 1;
                            let text = format!("🃏 Kārṭa: +1 Point to Player ({})", player_host_stats.total_cards).green().bold().to_string();
                            println!("{}", text);
                        } else if player_guest_stats.total_cards > player_host_stats.total_cards {
                            player_guest_final_score += 1;
                            let text = format!("🃏 Kārṭa: +1 Point to Player (Guest) ({})", player_guest_stats.total_cards).red().bold().to_string();
                            println!("{}", text);
                        } else {
                            println!("{}", "🃏 Kārṭa: Tie at 20-20! (0 points awarded)".dimmed());
                        }

                        if player_host_stats.diamond_count > player_guest_stats.diamond_count {
                            player_host_final_score += 1;
                            let text = format!("♦️ Dīnārī: +1 Point to Player ({})", player_host_stats.diamond_count).green().bold().to_string();
                            println!("{}", text);
                        } else if player_guest_stats.diamond_count > player_host_stats.diamond_count {
                            player_guest_final_score += 1;
                            let text = format!("♦️ Dīnārī: +1 Point to Player (Guest) ({})", player_guest_stats.diamond_count).red().bold().to_string();
                            println!("{}", text);
                        } else {
                            println!("{}", "♦️ Dīnārī: Tie at 5-5! (0 points awarded)".dimmed());
                        }

                        if player_host_stats.has_haya {
                            player_host_final_score += 1;
                            let text = format!("✨ Sab‘a l-ḥayya (7♦️): +1 Point to Player!").green().bold().to_string();
                            println!("{}", text);
                        } else if player_guest_stats.has_haya {
                            player_guest_final_score += 1;
                            let text = format!("✨ Sab‘a l-ḥayya (7♦️): +1 Point to Player (Guest)!").red().bold().to_string();
                            println!("{}", text);
                        }

                        if player_host_stats.sevens_count > player_guest_stats.sevens_count {
                            player_host_final_score += 1;
                            let text = format!("🔥 Barmīla (Most 7s): +1 Point to Player ({})", player_host_stats.sevens_count).green().bold().to_string();
                            println!("{}", text);
                        } else if player_guest_stats.sevens_count > player_host_stats.sevens_count {
                            player_guest_final_score += 1;
                            let text = format!("🔥 Barmīla (Most 7s): +1 Point to Player (Guest) ({})", player_guest_stats.sevens_count).red().bold().to_string();
                            println!("{}", text);
                        } else {
                            if player_host_stats.sixes_count > player_guest_stats.sixes_count {
                                player_host_final_score += 1;
                                let text = format!("🔥 Barmīla (Tie broken by Sixes): +1 Point to Player!").green().bold().to_string();
                                println!("{}", text);
                            } else if player_guest_stats.sixes_count > player_host_stats.sixes_count {
                                player_guest_final_score += 1;
                                let text = format!("🔥 Barmīla (Tie broken by Sixes): +1 Point to Player (Guest)!").red().bold().to_string();
                                println!("{}", text);
                            } else {
                                println!("{}","🔥 Barmīla: Complete Tie! (0 points awarded)".dimmed());
                            }
                        }

                        println!("-----------------------------");
                        println!("Bonus Chkobbas during game: Player (Host): {}, Player (Guest): {}", player_host_chkobbas, player_guest_chkobbas);
                        println!("-----------------------------");
                        println!("🏆 FINAL MATCH SCORE 🏆");

                        if player_host_final_score > player_guest_final_score {
                            let p_block = format!(" PLAYER (Host): {} Points ", player_host_final_score).green().bold().on_white().to_string();
                            let c_block = format!("Player (Guest): {} Points", player_guest_final_score).dimmed().to_string();

                            println!("{} | {}", p_block, c_block);
                        } else if player_guest_final_score > player_host_final_score {
                            let p_block = format!(" PLAYER (Host): {} Points", player_host_final_score).dimmed().to_string();
                            let c_block = format!(" Player (Guest): {} Points ", player_guest_final_score).red().bold().on_white().to_string();

                            println!("{} | {}", p_block, c_block);
                        } else {
                            let p_block = format!(" PLAYER (Host): {} Points", player_host_final_score).yellow().to_string();
                            let c_block = format!("Player (Guest): {} Points", player_guest_final_score).yellow().to_string();
                            println!("{} | {}", p_block, c_block);
                        }
                        // --- Build Guest-Specific Scoreboard Strings ---
                        let guest_card_winner = if player_guest_stats.total_cards > player_host_stats.total_cards { "Guest (You)" } else { "Host (Opponent)" };
                        let guest_diamond_winner = if player_guest_stats.diamond_count > player_host_stats.diamond_count { "Guest (You)" } else { "Host (Opponent)" };
                        let guest_haya_winner = if player_guest_stats.has_haya { "Guest (You)" } else { "Host (Opponent)" };
                        let guest_sevens_winner = if player_guest_stats.sevens_count > player_host_stats.sevens_count { "Guest (You)" } else { "Host (Opponent)" };

                        let final_game_msg = format!(
                            "=============================\n    FINAL CHKOBBA SCOREBOARD (GUEST VIEW)  \n=============================\n🃏 Kārṭa Winner: {}\n♦️ Dīnārī Winner: {}\n✨ 7♦️ Winner: {}\n🔥 Barmīla Winner: {}\n-----------------------------\n- Host Final Score: {} Points\n- Guest Final Score: {} Points\n============================-\n🏁 Game Over!",
                            guest_card_winner, 
                            guest_diamond_winner, 
                            guest_haya_winner, 
                            guest_sevens_winner, 
                            player_host_final_score, 
                            player_guest_final_score
                        );

                        // Send final state/scoreboard to guest before breaking
                        send_state_to_guest(&mut stream, &guest_hand, &table, &final_game_msg, "GAME_OVER");


                        total_matches_played += 1;


                        println!("=============================");
                        println!("Deck is empty! Game Over!");

                        game_over = true;
                }

                
            }
        }
        Err(e) => {
            println!("❌ Connection failed: {}", e);
        }
    }
}

pub fn run_client_connect() {
    print!("Enter host IP (or press Enter for 127.0.0.1:7878): ");
    io::stdout().flush().ok();

    let mut input = String::new();
    io::stdin().read_line(&mut input).expect("Failed to read host input");
    let trimmed = input.trim();

    let addr = if trimmed.is_empty() {
        "127.0.0.1:7878".to_string()
    } else if trimmed.contains(':') {
        trimmed.to_string()
    } else {
        format!("{trimmed}:7878")
    };

    println!("🔌 Attempting to connect to {addr}...");

    match TcpStream::connect(&addr) {
        Ok(mut stream) => {
            println!("🎉 Successfully connected to the host!");

            loop {
                let mut buffer = [0; 1024];
                let bytes_read = match stream.read(&mut buffer) {
                    Ok(0) => {
                        println!("❌ Disconnected from host.");
                        return;
                    }
                    Ok(n) => n,
                    Err(_) => return,
                };

                let message = String::from_utf8_lossy(&buffer[..bytes_read]);

                // 1. Handle INFO messages
                if let Some(info_part) = message.trim().split('|').find(|s| s.starts_with("INFO:")) {
                    let info_raw = info_part.strip_prefix("INFO:").unwrap();
                    println!("🎲 {}", info_raw);
                }

                // 2. Handle TABLE updates
                if let Some(table_part) = message.trim().split('|').find(|s| s.starts_with("TABLE:")) {
                    let table_raw = table_part.strip_prefix("TABLE:").unwrap();
                    println!("🏛️ Table cards: [{}]", table_raw.replace(',', "  "));
                }

                // 3. Check whose turn it is or if the game is over
                if message.contains("TURN:GAMEOVER") {
                    println!("\n{}", message); // Prints the final scoreboard sent via INFO/DEAL packet
                    println!("🎉 Game session has ended. Exiting client.");
                    break; // Exit the loop and close gracefully!
                } else if message.contains("TURN:GUEST") {
                    println!("👉 IT IS YOUR TURN!");
                    
                    let mut card_strings = Vec::new();
                    if let Some(deal_part) = message.trim().split('|').find(|s| s.starts_with("DEAL:")) {
                        let cards_raw = deal_part.strip_prefix("DEAL:").unwrap();
                        card_strings = cards_raw.split(',').map(|s| s.trim().to_string()).collect();
                    }

                    // Multiple choice
                    if message.contains("CHOICE_REQ:") {
                        if let Some(req_part) = message.split("CHOICE_REQ:").nth(1) {
                            let clean_req = req_part.split('|').next().unwrap_or(req_part);
                            let options: Vec<String> = clean_req
                            .split("::")
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();


                            let chosen_index = crate::ui::select_item_with_arrows(
                                &options,
                                || "Multiple captures found! Choose combination:".to_string(),
                                |opt| opt.clone(),
                            );

                            let resp_msg = format!("CHOICE_RESP:{}\n", chosen_index);
                            stream.write_all(resp_msg.as_bytes()).unwrap();
                        }
                    } else {
                        // Regular drop ONLY happens if there was no CHOICE_REQ!
                        let chosen_index = crate::ui::select_item_with_arrows(
                            &card_strings,
                            || "Which card to drop?".to_string(),
                            |card_str| card_str.clone(),
                        );

                        let play_msg = format!("PLAY:{}\n", chosen_index);
                        stream.write_all(play_msg.as_bytes()).unwrap();
                    }
                } else if message.contains("TURN:HOST") {
                    println!("⏳ Waiting for Host to make a move...");
                }
            }
        }
        Err(e) => {
            println!("❌ Could not connect to host: {e}. Is the host running?");
        }
    }
}