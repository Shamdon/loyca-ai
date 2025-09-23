use crate::constants::EMBEDDING_SIZE;
use crate::contextual_bandit::neural_ucb_diag::NeuralUCBDiag;
use crate::sql::sql::{
    get_currently_focused_app, get_recent_user_intentions, get_transitions_in_time_window,
    get_window_info_near_time,
};
use anyhow::Result;
use candle_core::{Device, Tensor};
use chrono::{Datelike, Duration, Timelike};
use std::collections::HashMap;

/// Represents the context for the bandit problem using real database data
#[derive(Clone)]
struct BanditContext {
    // User intention embedding (from user_intention_embeddings)
    user_intention_embedding: Vec<f32>,
    // User state (flowing, struggling, idle, focused, learning, communicating, entertaining)
    user_state: String,
    // Window description embedding (from windows_info_embeddings)
    window_embedding: Vec<f32>,
    // App category
    app_category: String,
    // Focus time in seconds
    focus_time: i64,
    // Time of day (0-23)
    hour_of_day: u32,
    // Day of week (0-6, Monday=0)
    day_of_week: u32,
    // Keywords similarity score (0-1)
    keywords_similarity: f32,
}

impl BanditContext {
    /// Convert to tensor representation for the neural network
    fn to_tensor(&self, device: &Device) -> Result<Tensor> {
        // Create feature vector with all contextual information
        let mut features = Vec::new();

        // Add user intention embedding (EMBEDDING_SIZE dimensions)
        features.extend(&self.user_intention_embedding);

        // Add window embedding (EMBEDDING_SIZE dimensions)
        features.extend(&self.window_embedding);

        // Encode user state as one-hot vector (7 states)
        let state_encoding = self.encode_user_state();
        features.extend(&state_encoding);

        // Encode app category as one-hot vector (let's assume 20 categories max)
        let category_encoding = self.encode_app_category();
        features.extend(&category_encoding);

        // Normalize focus time (log scale + normalization)
        let normalized_focus = ((self.focus_time as f32 + 1.0).ln() / 10.0).min(1.0);
        features.push(normalized_focus);

        // Encode time features (normalized)
        features.push(self.hour_of_day as f32 / 24.0);
        features.push(self.day_of_week as f32 / 7.0);

        // Add keywords similarity
        features.push(self.keywords_similarity);

        // Convert to tensor
        Ok(Tensor::from_vec(features, (1, self.feature_dim()), device)?)
    }

    fn feature_dim(&self) -> usize {
        EMBEDDING_SIZE * 2 + // user intention + window embeddings
        7 + // user states
        20 + // app categories
        4 // focus_time, hour, day, similarity
    }

    fn encode_user_state(&self) -> Vec<f32> {
        let states = [
            "flowing",
            "struggling",
            "idle",
            "focused",
            "learning",
            "communicating",
            "entertaining",
        ];
        let mut encoding = vec![0.0; 7];
        if let Some(idx) = states.iter().position(|&s| s == self.user_state) {
            encoding[idx] = 1.0;
        }
        encoding
    }

    fn encode_app_category(&self) -> Vec<f32> {
        let categories = [
            "code editor",
            "terminal",
            "document editor",
            "spreadsheets",
            "database tools",
            "email app",
            "chat/messaging",
            "video conferencing",
            "file manager",
            "music streaming",
            "video streaming",
            "social media",
            "online shopping",
            "research/browsing",
            "game",
            "loyca.ai",
            "other",
            "",
            "",
            "", // padding for 20 total
        ];
        let mut encoding = vec![0.0; 20];
        if let Some(idx) = categories.iter().position(|&c| c == self.app_category) {
            encoding[idx] = 1.0;
        }
        encoding
    }
}

/// Simulates the reward function based on user behavior
fn compute_reward(context: &BanditContext, action: usize, assist_accepted: bool) -> f32 {
    const NO_ASSIST: usize = 0;
    const ASSIST: usize = 1;

    match action {
        NO_ASSIST => {
            // No assistance provided
            if context.user_state == "flowing" || context.user_state == "focused" {
                0.5 // Good choice not to interrupt
            } else if context.user_state == "struggling" {
                -0.2 // Missed opportunity to help
            } else {
                0.0 // Neutral
            }
        }
        ASSIST => {
            if assist_accepted {
                // Assistance was accepted
                match context.user_state.as_str() {
                    "struggling" => 1.0,          // Perfect timing
                    "idle" => 0.7,                // Good timing
                    "learning" => 0.6,            // Helpful
                    "focused" | "flowing" => 0.2, // Interrupted but accepted
                    _ => 0.4,
                }
            } else {
                // Assistance was rejected
                match context.user_state.as_str() {
                    "flowing" | "focused" => -1.0, // Bad interruption
                    "struggling" => -0.3,          // Timing was right but content was wrong
                    _ => -0.5,
                }
            }
        }
        _ => 0.0,
    }
}

/// Calculate similarity between keyword sets using Jaccard similarity
fn calculate_keywords_similarity(keywords1: &str, keywords2: &str) -> f32 {
    let set1: std::collections::HashSet<_> = keywords1
        .split(',')
        .map(|s| s.trim().to_lowercase())
        .collect();
    let set2: std::collections::HashSet<_> = keywords2
        .split(',')
        .map(|s| s.trim().to_lowercase())
        .collect();

    if set1.is_empty() && set2.is_empty() {
        return 1.0;
    }
    if set1.is_empty() || set2.is_empty() {
        return 0.0;
    }

    let intersection = set1.intersection(&set2).count();
    let union = set1.union(&set2).count();

    intersection as f32 / union as f32
}

/// Fetches real contexts from the database
async fn fetch_real_contexts(limit: usize) -> Result<Vec<BanditContext>> {
    let mut contexts = Vec::new();

    // Get recent user intentions
    let user_intentions = get_recent_user_intentions(limit as u32)?;

    for intention in user_intentions {
        // Get window info around the same time
        let time_window_start = intention.created_at - Duration::minutes(5);
        let time_window_end = intention.created_at + Duration::minutes(5);

        // Get app transitions to find relevant PIDs
        let transitions = get_transitions_in_time_window(time_window_start, time_window_end)?;

        for transition in transitions {
            // Try to get window info for the transition
            if let Ok(window_info) =
                get_window_info_near_time(transition.to_pid, transition.created_at, 5)
            {
                // Calculate keywords similarity
                let keywords_similarity = calculate_keywords_similarity(
                    &intention.llm_keywords,
                    &window_info.llm_keywords,
                );

                // Extract time features
                let hour_of_day = intention.created_at.hour();
                let day_of_week = intention.created_at.weekday().num_days_from_monday();

                contexts.push(BanditContext {
                    user_intention_embedding: intention.user_intention_embedding.clone(),
                    user_state: intention.llm_user_state.clone(),
                    window_embedding: window_info.description_embedding.clone(),
                    app_category: window_info.llm_category.clone(),
                    focus_time: window_info.focus_time,
                    hour_of_day,
                    day_of_week,
                    keywords_similarity,
                });
            }
        }
    }

    Ok(contexts)
}

/// Test 6: Real-world scenario using database information
#[tokio::test]
async fn test_neural_ucb_with_real_database_data() -> Result<()> {
    // Initialize the database connection
    // Note: This assumes the database is already initialized with test data

    println!("\n--- Starting Real Database Test ---");
    println!("This test uses actual user behavior data from the database");

    // Setup Neural UCB
    let device = Device::Cpu;
    let feature_dim = EMBEDDING_SIZE * 2 + 7 + 20 + 4; // Total features
    let hidden_size = 256; // Larger network for complex patterns
    let mut agent = NeuralUCBDiag::new(feature_dim, 0.01, 0.1, hidden_size, &device)?;

    // Fetch real contexts from database
    let contexts = fetch_real_contexts(50).await?;

    if contexts.is_empty() {
        println!("No data available in database. Skipping test.");
        return Ok(());
    }

    println!("Loaded {} contexts from database", contexts.len());

    // Training statistics
    let mut total_reward = 0.0;
    let mut assist_decisions = 0;
    let mut no_assist_decisions = 0;
    let mut correct_decisions = 0;
    let mut state_performance: HashMap<String, (f32, usize)> = HashMap::new();

    println!(
        "\n{:^7}|{:^15}|{:^15}|{:^12}|{:^10}|{:^10}|{:^10}",
        "Round", "User State", "App Category", "Decision", "Accepted", "Reward", "Total"
    );
    println!("{}", "-".repeat(90));

    // Simulate rounds with real contexts
    for (round, context) in contexts.iter().enumerate() {
        // Create context tensor for both arms (NoAssist and Assist)
        let context_tensor = context.to_tensor(&device)?;
        let contexts_for_agent = Tensor::cat(&[&context_tensor, &context_tensor], 0)?;

        // Agent selects an action
        let (chosen_arm, _g_norm, _ave_sigma, _ave_rew) = agent.select(&contexts_for_agent)?;

        // Simulate whether assistance would be accepted based on context
        let assist_accepted = simulate_user_acceptance(context);

        // Calculate reward
        let reward = compute_reward(context, chosen_arm, assist_accepted);
        total_reward += reward;

        // Update statistics
        match chosen_arm {
            0 => no_assist_decisions += 1,
            1 => assist_decisions += 1,
            _ => {}
        }

        // Track if decision was optimal
        let optimal_decision = determine_optimal_decision(context);
        if chosen_arm == optimal_decision {
            correct_decisions += 1;
        }

        // Track performance by user state
        let entry = state_performance
            .entry(context.user_state.clone())
            .or_insert((0.0, 0));
        entry.0 += reward;
        entry.1 += 1;

        // Train the agent
        let training_context = contexts_for_agent.narrow(0, chosen_arm, 1)?;
        agent.train_batch(&training_context, reward)?;

        // Display progress
        if round % 5 == 0 || round == contexts.len() - 1 {
            let decision_str = if chosen_arm == 0 {
                "NoAssist"
            } else {
                "Assist"
            };
            let accepted_str = if chosen_arm == 1 {
                if assist_accepted {
                    "Yes"
                } else {
                    "No"
                }
            } else {
                "-"
            };

            println!(
                "| {:<5} | {:<13} | {:<13} | {:<10} | {:<8} | {:>8.2} | {:>8.2}",
                round + 1,
                &context.user_state[..13.min(context.user_state.len())],
                &context.app_category[..13.min(context.app_category.len())],
                decision_str,
                accepted_str,
                reward,
                total_reward
            );
        }
    }

    println!("{}", "-".repeat(90));

    // Print summary statistics
    println!("\n=== Performance Summary ===");
    println!("Total Rounds: {}", contexts.len());
    println!("Total Reward: {:.2}", total_reward);
    println!(
        "Average Reward: {:.3}",
        total_reward / contexts.len() as f32
    );
    println!(
        "Correct Decisions: {} ({:.1}%)",
        correct_decisions,
        correct_decisions as f32 / contexts.len() as f32 * 100.0
    );
    println!("\nDecision Distribution:");
    println!(
        "  Assist: {} ({:.1}%)",
        assist_decisions,
        assist_decisions as f32 / contexts.len() as f32 * 100.0
    );
    println!(
        "  No Assist: {} ({:.1}%)",
        no_assist_decisions,
        no_assist_decisions as f32 / contexts.len() as f32 * 100.0
    );

    println!("\nPerformance by User State:");
    for (state, (total_reward, count)) in state_performance.iter() {
        println!(
            "  {}: {:.3} avg reward ({} samples)",
            state,
            total_reward / *count as f32,
            count
        );
    }

    // Assert minimum performance
    let avg_reward = total_reward / contexts.len() as f32;
    assert!(
        avg_reward > -0.2,
        "Average reward {} is too low, model is not learning effectively",
        avg_reward
    );

    let accuracy = correct_decisions as f32 / contexts.len() as f32;
    assert!(
        accuracy > 0.4,
        "Accuracy {} is below minimum threshold of 40%",
        accuracy
    );

    Ok(())
}

/// Simulates whether a user would accept assistance based on context
fn simulate_user_acceptance(context: &BanditContext) -> bool {
    use rand::Rng;
    let mut rng = rand::rng();

    // Acceptance probability based on user state and context
    let base_probability = match context.user_state.as_str() {
        "struggling" => 0.8,
        "idle" => 0.6,
        "learning" => 0.7,
        "focused" => 0.3,
        "flowing" => 0.2,
        "communicating" => 0.4,
        "entertaining" => 0.3,
        _ => 0.5,
    };

    // Adjust based on focus time (longer focus = less likely to accept)
    let focus_adjustment = if context.focus_time > 300 {
        -0.2
    } else if context.focus_time < 30 {
        0.1
    } else {
        0.0
    };

    // Adjust based on keywords similarity (higher similarity = more relevant assistance)
    let similarity_adjustment = context.keywords_similarity * 0.3;

    // Time of day adjustment (late night/early morning = less likely)
    let hour_adjustment = if context.hour_of_day < 6 || context.hour_of_day > 22 {
        -0.1
    } else {
        0.0
    };

    let final_probability =
        (base_probability + focus_adjustment + similarity_adjustment + hour_adjustment)
            .max(0.0)
            .min(1.0);

    rng.random::<f32>() < final_probability
}

/// Determines the optimal decision based on context
fn determine_optimal_decision(context: &BanditContext) -> usize {
    const NO_ASSIST: usize = 0;
    const ASSIST: usize = 1;

    match context.user_state.as_str() {
        "struggling" => ASSIST,
        "idle" if context.focus_time < 60 => ASSIST,
        "learning" if context.keywords_similarity > 0.5 => ASSIST,
        "flowing" | "focused" => NO_ASSIST,
        _ => {
            // For other states, decision depends on focus time and similarity
            if context.focus_time < 30 && context.keywords_similarity > 0.3 {
                ASSIST
            } else {
                NO_ASSIST
            }
        }
    }
}

#[cfg(test)]
mod integration_tests {
    use super::*;

    /// Test context feature extraction
    #[test]
    fn test_context_feature_extraction() -> Result<()> {
        let device = Device::Cpu;

        let context = BanditContext {
            user_intention_embedding: vec![0.1; EMBEDDING_SIZE],
            user_state: "focused".to_string(),
            window_embedding: vec![0.2; EMBEDDING_SIZE],
            app_category: "code editor".to_string(),
            focus_time: 120,
            hour_of_day: 14,
            day_of_week: 2,
            keywords_similarity: 0.75,
        };

        let tensor = context.to_tensor(&device)?;
        assert_eq!(tensor.dims(), vec![1, context.feature_dim()]);

        // Verify one-hot encoding for state
        let state_encoding = context.encode_user_state();
        assert_eq!(state_encoding[3], 1.0); // "focused" is at index 3
        assert_eq!(state_encoding.iter().sum::<f32>(), 1.0);

        // Verify one-hot encoding for category
        let category_encoding = context.encode_app_category();
        assert_eq!(category_encoding[0], 1.0); // "code editor" is at index 0
        assert_eq!(category_encoding.iter().filter(|&&x| x == 1.0).count(), 1);

        Ok(())
    }

    /// Test reward computation logic
    #[test]
    fn test_reward_computation() {
        // Test 1: Flowing state with no assistance (good choice)
        let context1 = BanditContext {
            user_intention_embedding: vec![0.0; EMBEDDING_SIZE],
            user_state: "flowing".to_string(),
            window_embedding: vec![0.0; EMBEDDING_SIZE],
            app_category: "code editor".to_string(),
            focus_time: 300,
            hour_of_day: 10,
            day_of_week: 1,
            keywords_similarity: 0.5,
        };
        assert_eq!(compute_reward(&context1, 0, false), 0.5);

        // Test 2: Struggling state with assistance accepted (perfect)
        let context2 = BanditContext {
            user_state: "struggling".to_string(),
            ..context1.clone()
        };
        assert_eq!(compute_reward(&context2, 1, true), 1.0);

        // Test 3: Focused state with unwanted assistance (bad)
        let context3 = BanditContext {
            user_state: "focused".to_string(),
            ..context1
        };
        assert_eq!(compute_reward(&context3, 1, false), -1.0);
    }

    /// Test keywords similarity calculation
    #[test]
    fn test_keywords_similarity() {
        assert_eq!(
            calculate_keywords_similarity("rust, programming", "rust, coding"),
            1.0 / 3.0
        );
        assert_eq!(
            calculate_keywords_similarity("rust, programming", "rust, programming"),
            1.0
        );
        assert_eq!(calculate_keywords_similarity("", ""), 1.0);
        assert_eq!(calculate_keywords_similarity("test", ""), 0.0);
    }
}
