use crate::contextual_bandit::neural_ucb_diag::NeuralUCBDiag;
use anyhow::Result;
use candle_core::{Device, Tensor};
use chrono::{DateTime, Datelike, Duration, Timelike, Utc};
use rand::prelude::*;
use std::collections::HashMap;

/// Represents synthetic context data similar to what would be stored in the database
#[derive(Clone)]
struct SyntheticContext {
    // User state
    user_state: String,
    // App category
    app_category: String,
    // Focus time in seconds
    focus_time: i64,
    // Time of day (0-23)
    hour_of_day: u32,
    // Day of week (0-6)
    day_of_week: u32,
    // Timestamp
    created_at: DateTime<Utc>,
}

impl SyntheticContext {
    /// Generate a random synthetic context
    fn generate_random(rng: &mut impl Rng, timestamp: DateTime<Utc>) -> Self {
        let states = vec![
            "flowing",
            "struggling",
            "idle",
            "focused",
            "learning",
            "communicating",
            "entertaining",
        ];

        let categories = vec![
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
            "other",
        ];

        // Generate correlated features
        let user_state = states.choose(rng).unwrap().to_string();

        // Category selection biased by user state
        let app_category = match user_state.as_str() {
            "flowing" | "focused" => {
                if rng.random_bool(0.7) {
                    ["code editor", "terminal", "document editor"]
                        .choose(rng)
                        .unwrap()
                } else {
                    categories.choose(rng).unwrap()
                }
            }
            "struggling" => {
                if rng.random_bool(0.6) {
                    ["research/browsing", "code editor", "terminal"]
                        .choose(rng)
                        .unwrap()
                } else {
                    categories.choose(rng).unwrap()
                }
            }
            "entertaining" => {
                if rng.random_bool(0.8) {
                    ["video streaming", "music streaming", "social media", "game"]
                        .choose(rng)
                        .unwrap()
                } else {
                    categories.choose(rng).unwrap()
                }
            }
            "communicating" => {
                if rng.random_bool(0.75) {
                    ["email app", "chat/messaging", "video conferencing"]
                        .choose(rng)
                        .unwrap()
                } else {
                    categories.choose(rng).unwrap()
                }
            }
            _ => categories.choose(rng).unwrap(),
        }
        .to_string();

        // Focus time correlates with user state
        let focus_time = match user_state.as_str() {
            "flowing" | "focused" => rng.random_range(180..1800), // 3-30 minutes
            "struggling" => rng.random_range(10..120),            // 10 seconds to 2 minutes
            "idle" => rng.random_range(30..300),                  // 30 seconds to 5 minutes
            _ => rng.random_range(60..600),                       // 1-10 minutes
        };

        SyntheticContext {
            user_state,
            app_category,
            focus_time,
            hour_of_day: timestamp.hour(),
            day_of_week: timestamp.weekday().num_days_from_monday(),
            created_at: timestamp,
        }
    }

    /// Convert to tensor representation
    fn to_tensor(&self, device: &Device) -> Result<Tensor> {
        let mut features = Vec::new();

        // Encode user state as one-hot
        let state_encoding = encode_user_state(&self.user_state);
        features.extend(&state_encoding);

        // Encode app category as one-hot
        let category_encoding = encode_app_category(&self.app_category);
        features.extend(&category_encoding);

        // Normalize focus time
        let normalized_focus = ((self.focus_time as f32 + 1.0).ln() / 10.0).min(1.0);
        features.push(normalized_focus);

        // Time features
        features.push(self.hour_of_day as f32 / 24.0);
        features.push(self.day_of_week as f32 / 7.0);

        Ok(Tensor::from_vec(features, (1, self.feature_dim()), device)?)
    }

    fn feature_dim(&self) -> usize {
        7 + 20 + 3
    }
}

fn encode_user_state(state: &str) -> Vec<f32> {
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
    if let Some(idx) = states.iter().position(|&s| s == state) {
        encoding[idx] = 1.0;
    }
    encoding
}

fn encode_app_category(category: &str) -> Vec<f32> {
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
        "", // padding
    ];
    let mut encoding = vec![0.0; 20];
    if let Some(idx) = categories.iter().position(|&c| c == category) {
        encoding[idx] = 1.0;
    }
    encoding
}

/// Simulate user behavior based on context
struct UserSimulator {
    acceptance_bias: f32,
    state_preferences: HashMap<String, f32>,
}

impl UserSimulator {
    fn new() -> Self {
        let mut state_preferences = HashMap::new();
        state_preferences.insert("struggling".to_string(), 0.8);
        state_preferences.insert("idle".to_string(), 0.6);
        state_preferences.insert("learning".to_string(), 0.65);
        state_preferences.insert("focused".to_string(), 0.25);
        state_preferences.insert("flowing".to_string(), 0.15);
        state_preferences.insert("communicating".to_string(), 0.4);
        state_preferences.insert("entertaining".to_string(), 0.3);

        Self {
            acceptance_bias: 0.0,
            state_preferences,
        }
    }

    /// Get the acceptance probability for a context (deterministic)
    fn get_acceptance_probability(&self, context: &SyntheticContext) -> f32 {
        let base_prob = self
            .state_preferences
            .get(&context.user_state)
            .unwrap_or(&0.5);

        // Adjust based on focus time
        let focus_adjustment = if context.focus_time > 600 {
            -0.3
        } else if context.focus_time < 30 {
            0.2
        } else {
            0.0
        };

        // Time of day adjustment
        let hour_adjustment = if context.hour_of_day < 6 || context.hour_of_day > 22 {
            -0.2
        } else if context.hour_of_day >= 9 && context.hour_of_day <= 17 {
            0.1
        } else {
            0.0
        };

        (base_prob + self.acceptance_bias + focus_adjustment + hour_adjustment)
            .max(0.0)
            .min(1.0)
    }

    fn would_accept_assistance(&self, context: &SyntheticContext, rng: &mut impl Rng) -> bool {
        let final_prob = self.get_acceptance_probability(context);
        rng.random::<f32>() < final_prob
    }

    fn compute_reward(&self, context: &SyntheticContext, action: usize, accepted: bool) -> f32 {
        const NO_ASSIST: usize = 0;
        const ASSIST: usize = 1;

        match action {
            NO_ASSIST => match context.user_state.as_str() {
                "flowing" | "focused" => 1.0,
                "struggling" => -1.0,
                "idle" => -0.3,
                _ => 0.0,
            },
            ASSIST => {
                if accepted {
                    match context.user_state.as_str() {
                        "struggling" => 1.0,
                        "idle" => 0.7,
                        "learning" => 0.6,
                        "focused" | "flowing" => 0.3,
                        _ => 0.1,
                    }
                } else {
                    match context.user_state.as_str() {
                        "flowing" | "focused" => -1.0,
                        "struggling" => -0.2,
                        _ => -0.5,
                    }
                }
            }
            _ => 0.0,
        }
    }
}

/// Test 7: Synthetic data test that simulates database-like scenarios
#[test]
fn test_neural_ucb_with_synthetic_data() -> Result<()> {
    println!("\n--- Starting Synthetic Data Test ---");
    println!("Simulating user assistance scenarios with synthetic data");

    // Setup
    let device = Device::Cpu;
    let feature_dim = 7 + 20 + 3;
    let hidden_size = 64;
    let mut agent = NeuralUCBDiag::new(feature_dim, 0.1, 1.0, hidden_size, &device)?;

    // Initialize simulator and RNG
    let mut rng = StdRng::seed_from_u64(42);
    let user_sim = UserSimulator::new();

    // Generate synthetic contexts over time
    let mut contexts = Vec::new();
    let mut current_time = Utc::now() - Duration::hours(24);

    for _ in 0..500 {
        contexts.push(SyntheticContext::generate_random(&mut rng, current_time));
        current_time = current_time + Duration::minutes(rng.random_range(1..30));
    }

    // Training loop
    let mut total_reward = 0.0;
    let mut total_regret = 0.0;
    let mut decisions = vec![0, 0]; // [no_assist, assist]
    let mut state_rewards: HashMap<String, Vec<f32>> = HashMap::new();
    let mut acceptance_rate = Vec::new();

    println!(
        "\n{:^7}|{:^15}|{:^15}|{:^10}|{:^10}|{:^10}|{:^10}|{:^10}",
        "Round", "State", "Category", "Action", "Reward", "Regret", "Avg", "AssistRate"
    );
    println!("{}", "-".repeat(110));

    for (round, context) in contexts.iter().enumerate() {
        // Prepare context for both arms
        let context_tensor = context.to_tensor(&device)?;
        // NoAssist arm gets zero context (context-independent)
        let zero_context = Tensor::zeros((1, feature_dim), candle_core::DType::F32, &device)?;
        // Assist arm gets the actual user context
        let contexts_for_agent = Tensor::cat(&[&zero_context, &context_tensor], 0)?;

        // Agent decision
        let (chosen_arm, _, _, _) = agent.select(&contexts_for_agent)?;
        decisions[chosen_arm] += 1;

        // User response
        let accepted = if chosen_arm == 1 {
            let acc = user_sim.would_accept_assistance(context, &mut rng);
            acceptance_rate.push(if acc { 1.0 } else { 0.0 });
            acc
        } else {
            false
        };

        // Compute reward
        let reward = user_sim.compute_reward(context, chosen_arm, accepted);
        total_reward += reward;

        // Calculate expected optimal reward and regret deterministically
        let no_assist_reward = user_sim.compute_reward(context, 0, false);
        let accept_prob = user_sim.get_acceptance_probability(context);
        let assist_reward_if_accepted = user_sim.compute_reward(context, 1, true);
        let assist_reward_if_rejected = user_sim.compute_reward(context, 1, false);

        // Expected reward for assist action
        let expected_assist_reward = accept_prob * assist_reward_if_accepted
            + (1.0 - accept_prob) * assist_reward_if_rejected;

        let optimal_reward = no_assist_reward.max(expected_assist_reward);
        let regret = optimal_reward - reward;
        total_regret += regret;

        // Track state performance
        state_rewards
            .entry(context.user_state.clone())
            .or_insert_with(Vec::new)
            .push(reward);

        // Train agent
        let training_context = contexts_for_agent.narrow(0, chosen_arm, 1)?;
        agent.train(&training_context, reward)?;

        // Display progress
        if round % 20 == 0 || round == contexts.len() - 1 {
            let action_str = if chosen_arm == 0 {
                "NoAssist"
            } else {
                "Assist"
            };
            let avg_reward = total_reward / (round + 1) as f32;
            let current_assist_rate = decisions[1] as f32 / (round + 1) as f32 * 100.0;

            println!(
                "| {:<5} | {:<13} | {:<13} | {:<8} | {:>8.2} | {:>8.2} | {:>8.3} | {:>8.1}%",
                round + 1,
                &context.user_state[..13.min(context.user_state.len())],
                &context.app_category[..13.min(context.app_category.len())],
                action_str,
                reward,
                regret,
                avg_reward,
                current_assist_rate
            );
        }
    }

    println!("{}", "-".repeat(110));

    // Compute statistics
    let avg_reward = total_reward / contexts.len() as f32;
    let avg_regret = total_regret / contexts.len() as f32;
    let assist_rate = decisions[1] as f32 / contexts.len() as f32;
    let avg_acceptance = if !acceptance_rate.is_empty() {
        acceptance_rate.iter().sum::<f32>() / acceptance_rate.len() as f32
    } else {
        0.0
    };

    println!("\n=== Performance Summary ===");
    println!("Total Rounds: {}", contexts.len());
    println!("Average Reward: {:.3}", avg_reward);
    println!("Average Regret: {:.3}", avg_regret);
    println!("Cumulative Regret: {:.2}", total_regret);
    println!("Assist Rate: {:.1}%", assist_rate * 100.0);
    println!("Acceptance Rate: {:.1}%", avg_acceptance * 100.0);

    println!("\n=== Performance by State ===");
    for (state, rewards) in state_rewards.iter() {
        let avg = rewards.iter().sum::<f32>() / rewards.len() as f32;
        println!("  {}: {:.3} (n={})", state, avg, rewards.len());
    }

    // Assertions
    assert!(avg_reward > -0.1, "Average reward too low: {}", avg_reward);
    assert!(
        assist_rate > 0.2 && assist_rate < 0.8,
        "Assist rate out of reasonable range: {}",
        assist_rate
    );

    Ok(())
}

/// Test 8: Adaptation test - verify the agent adapts to changing user preferences
#[test]
fn test_neural_ucb_adaptation() -> Result<()> {
    println!("\n--- Starting Adaptation Test ---");

    let device = Device::Cpu;
    let feature_dim = 7 + 20 + 3;
    let hidden_size = 64;
    let mut agent = NeuralUCBDiag::new(feature_dim, 0.1, 1.0, hidden_size, &device)?;

    let mut rng = StdRng::seed_from_u64(123);
    let mut user_sim = UserSimulator::new();

    // Phase 1: User prefers assistance
    println!("\nPhase 1: User prefers assistance");
    user_sim.acceptance_bias = 0.3;
    let mut phase1_rewards = Vec::new();

    for i in 0..50 {
        let context = SyntheticContext::generate_random(&mut rng, Utc::now());
        let context_tensor = context.to_tensor(&device)?;
        // NoAssist arm gets zero context (context-independent)
        let zero_context = Tensor::zeros((1, feature_dim), candle_core::DType::F32, &device)?;
        // Assist arm gets the actual user context
        let contexts_for_agent = Tensor::cat(&[&zero_context, &context_tensor], 0)?;

        let (chosen_arm, _, _, _) = agent.select(&contexts_for_agent)?;
        let accepted = if chosen_arm == 1 {
            user_sim.would_accept_assistance(&context, &mut rng)
        } else {
            false
        };

        let reward = user_sim.compute_reward(&context, chosen_arm, accepted);
        phase1_rewards.push(reward);

        let training_context = contexts_for_agent.narrow(0, chosen_arm, 1)?;
        agent.train(&training_context, reward)?;

        if i % 5 == 0 {
            let avg = phase1_rewards.iter().sum::<f32>() / phase1_rewards.len() as f32;
            println!("  Round {}: Avg reward = {:.3}", i + 1, avg);
        }
    }

    let phase1_avg = phase1_rewards.iter().sum::<f32>() / phase1_rewards.len() as f32;

    // Phase 2: User becomes resistant to assistance
    println!("\nPhase 2: User becomes resistant to assistance");
    user_sim.acceptance_bias = -0.4;
    let mut phase2_rewards = Vec::new();

    for i in 0..50 {
        let context = SyntheticContext::generate_random(&mut rng, Utc::now());
        let context_tensor = context.to_tensor(&device)?;
        let contexts_for_agent = Tensor::cat(&[&context_tensor, &context_tensor], 0)?;

        let (chosen_arm, _, _, _) = agent.select(&contexts_for_agent)?;
        let accepted = if chosen_arm == 1 {
            user_sim.would_accept_assistance(&context, &mut rng)
        } else {
            false
        };

        let reward = user_sim.compute_reward(&context, chosen_arm, accepted);
        phase2_rewards.push(reward);

        let training_context = contexts_for_agent.narrow(0, chosen_arm, 1)?;
        agent.train_batch(&training_context, reward)?;

        if i % 5 == 0 {
            let avg = phase2_rewards[phase2_rewards.len().saturating_sub(5)..]
                .iter()
                .sum::<f32>()
                / 5.0_f32.min(phase2_rewards.len() as f32);
            println!("  Round {}: Recent avg reward = {:.3}", i + 1, avg);
        }
    }

    // Check adaptation: last 20 rounds of phase 2 should be better than first 20
    let early_phase2_avg = phase2_rewards[..20].iter().sum::<f32>() / 20.0;
    let late_phase2_avg = phase2_rewards[30..].iter().sum::<f32>() / 20.0;

    println!("\n=== Adaptation Results ===");
    println!("Phase 1 average: {:.3}", phase1_avg);
    println!("Phase 2 early average: {:.3}", early_phase2_avg);
    println!("Phase 2 late average: {:.3}", late_phase2_avg);
    println!(
        "Improvement in Phase 2: {:.3}",
        late_phase2_avg - early_phase2_avg
    );

    // Assert that the agent adapted
    assert!(
        late_phase2_avg > early_phase2_avg,
        "Agent failed to adapt to changing preferences"
    );

    Ok(())
}
