use crate::audio::play_sound;
use crate::card::{Card, Rank, Suit};
use crate::ui;
use itertools::Itertools;
use rand::RngExt;
use rand::prelude::IndexedRandom;


/* SOUNDS */
pub const SHUFFLE_SOUND: &[u8] = include_bytes!("../assets/shuffle.mp3");
pub const NICE_CHKOBBA_SOUND: &[u8] = include_bytes!("../assets/nice_chkobba.mp3");
pub const SWEEP_SOUND: &[u8] = include_bytes!("../assets/sweep.mp3");
pub const VICTORY_SOUND: &[u8] = include_bytes!("../assets/victory_clap.mp3");
pub const LOSS_SOUND: &[u8] = include_bytes!("../assets/lost_game.mp3");
pub const TABLE_SLAM_SOUND: &[u8] = include_bytes!("../assets/table_slam.mp3");

pub const TAKING_CARD1_SOUND: &[u8] = include_bytes!("../assets/taking_card1.mp3");
pub const TAKING_CARD2_SOUND: &[u8] = include_bytes!("../assets/taking_card2.mp3");
pub const TAKING_CARD3_SOUND: &[u8] = include_bytes!("../assets/taking_card3.mp3");

pub fn play_random_capture_sound<R: rand::Rng + ?Sized>(rng: &mut R) {
    let card_sounds = [TAKING_CARD1_SOUND, TAKING_CARD2_SOUND, TAKING_CARD3_SOUND];

    if let Some(&chosen_sound) = card_sounds.choose(rng) {
        play_sound(chosen_sound);
    }
}

pub fn draw_cards(deck: &mut Vec<Card>, num_card: usize ) -> Vec<Card> {
    let mut disposal_cards: Vec<Card> = vec![];
    for _ in 0..num_card {
        if let Some(card) = deck.pop() {
            disposal_cards.push(card);
        }
    }
    disposal_cards
}

/// Finds ALL valid combinations of table card indices that sum up to `target_value`.
pub fn find_all_captures(table: &[Card], target_value: usize) -> Vec<Vec<usize>> {
    let mut all_captures = Vec::new();

    // Try every possible combination size from 1 up to the total cards on the table
    for combo_size in 1..=table.len() {
        for combo_indices in (0..table.len()).combinations(combo_size) {
            let sum: usize = combo_indices.iter()
                .map(|&idx| table[idx].rank.value())
                .sum();

            if sum == target_value {
                all_captures.push(combo_indices);
            }
        }
    }

    all_captures
}

pub fn process_turn(
    dropped_card: Card, 
    table: &mut Vec<Card>, 
    won_cards: &mut Vec<Card>, 
    player_name: &str, 
    is_human: bool,
    cpu_chosen_indices: Option<Vec<usize>>,
) -> (bool, String) {
    let mut log = String::new();
    let target = dropped_card.rank.value();

    // 🤖 If CPU is playing...
    if !is_human {
        if let Some(mut chosen_indices) = cpu_chosen_indices {
            chosen_indices.sort_by(|a, b| b.cmp(a));

            let prefix = if chosen_indices.len() == 1 {
                format!("Direct match! {} captured ", player_name)
            } else {
                format!("{} chose combo! Captured ", player_name)
            };
            log.push_str(&prefix);
            print!("{}", prefix);

            for &idx in &chosen_indices {
                let card = table.remove(idx);
                let card_str = format!("{} ", card.format_card());
                log.push_str(&card_str);
                print!("{}", card_str);
                won_cards.push(card);
            }
            
            let suffix = format!("with {}\n", dropped_card.format_card());
            log.push_str(&suffix);
            print!("{}", suffix);

            won_cards.push(dropped_card);
            
            let total_str = format!("{} total captured cards: {}\n", player_name, won_cards.len());
            log.push_str(&total_str);
            println!("{}", total_str.trim_end());

            return (true, log);
        } else {
            let msg = format!("No match for {}. {} played to the table.\n", dropped_card.format_card(), player_name);
            print!("{}", msg);
            log.push_str(&msg);
            table.push(dropped_card);
            return (false, log);
        }
    }

    // 👤 HUMAN TURN LOGIC (Unchanged - uses interactive menus when choices exist)
    let captures = find_all_captures(table, target);

    if captures.is_empty() {
        let empty_capture_msg = format!("No match for {}. {} played to the table.\n", dropped_card.format_card(), player_name);
        print!("{}", empty_capture_msg);
        log.push_str(&empty_capture_msg);
        table.push(dropped_card);
        return (false, empty_capture_msg);
    } else {
        let single_card_captures: Vec<Vec<usize>> = captures
            .iter()
            .filter(|combo| combo.len() == 1)
            .cloned()
            .collect();

        if !single_card_captures.is_empty() {
            let choice_idx = if single_card_captures.len() == 1 {
                0
            } else {
                ui::select_capture_with_arrows(&single_card_captures, table, &dropped_card)
            };

            let mut chosen_indices = single_card_captures[choice_idx].clone();
            chosen_indices.sort_by(|a, b| b.cmp(a));

            let mut log_msg = format!("Direct match! {} captured ", player_name);
            print!("{}", log_msg);

            for &idx in &chosen_indices {
                let card = table.remove(idx);
                let card_str = format!("{} ", card.format_card());
                print!("{}", card_str);
                log_msg.push_str(&card_str); // ✨ Keeps the network log complete for the Guest!
                won_cards.push(card);
            }
            
            let suffix = format!("with {}\n", dropped_card.format_card());
            print!("{}", suffix);
            log_msg.push_str(&suffix);
            
            won_cards.push(dropped_card);
            
            let total_msg = format!("{} total captured cards: {}\n", player_name, won_cards.len());
            print!("{}", total_msg);
            log_msg.push_str(&total_msg);
            
            return (true, log_msg);
        }

        if captures.len() == 1 {
            let mut chosen_indices = captures[0].clone();
            chosen_indices.sort_by(|a, b| b.cmp(a));

            let mut log_msg = format!("Combo match! {} captured ", player_name);
            print!("Combo match! {} captured ", player_name);

            for &idx in &chosen_indices {
                let card = table.remove(idx);
                let card_str = format!("{} ", card.format_card());
                print!("{}", card_str);
                log_msg.push_str(&card_str);
                won_cards.push(card);
            }
            
            let suffix = format!("with {}\n", dropped_card.format_card());
            print!("{}", suffix);
            log_msg.push_str(&suffix);
            
            won_cards.push(dropped_card);
            
            let total_msg = format!("{} total captured cards: {}\n", player_name, won_cards.len());
            print!("{}", total_msg);
            log_msg.push_str(&total_msg);

            return (true, log_msg);
        }   else {
                let choice_idx = ui::select_capture_with_arrows(&captures, table, &dropped_card);
                let mut chosen_indices = captures[choice_idx].clone();
                chosen_indices.sort_by(|a, b| b.cmp(a));

                let mut log_msg = format!("{} chose combo! Captured ", player_name);
                print!("{} chose combo! Captured ", player_name);

                for &idx in &chosen_indices {
                    let card = table.remove(idx);
                    let card_str = format!("{} ", card.format_card());
                    print!("{}", card_str);
                    log_msg.push_str(&card_str);
                    won_cards.push(card);
                }
                
                let suffix = format!("with {}\n", dropped_card.format_card());
                print!("{}", suffix);
                log_msg.push_str(&suffix);

                won_cards.push(dropped_card);
                
                let total_msg = format!("{} total captured cards: {}\n", player_name, won_cards.len());
                print!("{}", total_msg);
                log_msg.push_str(&total_msg);

                return (true, log_msg);
            }
        }
}
pub fn pick_initial_dealer() -> GameEntity {
    let mut rng = rand::rng();
    // Generates a boolean (50/50 chance) to choose the starting dealer
    if rng.random_bool(0.5) {
        GameEntity::Player
    } else {
        GameEntity::Cpu
    }
}

pub struct PileStats {
    pub total_cards: usize,
    pub diamond_count: usize,
    pub has_haya: bool,
    pub sevens_count: usize,
    pub sixes_count: usize,
}
pub fn calculate_pile_stats(won_cards: &[Card]) -> PileStats {
    // 1. Count Total Cards
    let total_cards = won_cards.len();

    // 2. Count Diamonds (Dīnārī)
    let diamond_count = won_cards.iter()
        .filter(|card| card.suit == Suit::Diamonds)
        .count();

    // 3. Find the 7 of Diamonds (Sabʿa l-ḥayya)
    let has_haya = won_cards.iter()
        .any(|card| card.suit == Suit::Diamonds && card.rank == Rank::Seven);

    // 4. Count all 7s (For El Barmīla)
    let sevens_count = won_cards.iter()
        .filter(|card| card.rank == Rank::Seven)
        .count();

    // 5. Count all 6s (The Tie-Breaker for El Barmīla)
    let sixes_count = won_cards.iter()
        .filter(|card| card.rank == Rank::Six)
        .count();

    // Return the struct bundling all our chained iterator results!
    PileStats {
        total_cards,
        diamond_count,
        has_haya,
        sevens_count,
        sixes_count,
    }
}
#[derive(Clone, Copy, PartialEq)]
pub enum GameEntity {
    Player,
    Cpu
}

