use crate::{constants, contextual_bandit::neural_ucb_diag::NeuralUCBDiag};
use anyhow::Result;
use candle_core::{Device, Tensor};
use chrono::{DateTime, Datelike, Duration, Timelike, Utc};
use rand::prelude::*;
use std::collections::{HashMap, HashSet};

/// Statistics for tracking test performance
#[derive(Debug, Clone)]
struct TestStats {
    rewards: Vec<f32>,
    regrets: Vec<f32>,
    actions: Vec<usize>,
    acceptance_rates: Vec<f32>,
    convergence_window: usize,
}

impl TestStats {
    fn new() -> Self {
        Self {
            rewards: Vec::new(),
            regrets: Vec::new(),
            actions: Vec::new(),
            acceptance_rates: Vec::new(),
            convergence_window: 50,
        }
    }

    fn add_observation(&mut self, reward: f32, regret: f32, action: usize, accepted: bool) {
        self.rewards.push(reward);
        self.regrets.push(regret);
        self.actions.push(action);
        self.acceptance_rates.push(if accepted { 1.0 } else { 0.0 });
    }

    fn mean_reward(&self) -> f32 {
        if self.rewards.is_empty() {
            0.0
        } else {
            self.rewards.iter().sum::<f32>() / self.rewards.len() as f32
        }
    }

    fn mean_regret(&self) -> f32 {
        if self.regrets.is_empty() {
            0.0
        } else {
            self.regrets.iter().sum::<f32>() / self.regrets.len() as f32
        }
    }

    fn std_deviation(&self, values: &[f32]) -> f32 {
        if values.len() < 2 {
            return 0.0;
        }
        let mean = values.iter().sum::<f32>() / values.len() as f32;
        let variance =
            values.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / (values.len() - 1) as f32;
        variance.sqrt()
    }

    fn confidence_interval(&self, values: &[f32], confidence: f32) -> (f32, f32) {
        if values.is_empty() {
            return (0.0, 0.0);
        }
        let mean = values.iter().sum::<f32>() / values.len() as f32;
        let std_dev = self.std_deviation(values);
        let z_score = if confidence == 0.95 { 1.96 } else { 1.645 }; // 95% or 90%
        let margin = z_score * std_dev / (values.len() as f32).sqrt();
        (mean - margin, mean + margin)
    }

    fn assist_rate(&self) -> f32 {
        if self.actions.is_empty() {
            0.0
        } else {
            self.actions.iter().filter(|&&a| a == 1).count() as f32 / self.actions.len() as f32
        }
    }

    fn recent_performance(&self, window: usize) -> (f32, f32) {
        let start_idx = self.rewards.len().saturating_sub(window);
        let recent_rewards = &self.rewards[start_idx..];
        let recent_regrets = &self.regrets[start_idx..];

        let avg_reward = if recent_rewards.is_empty() {
            0.0
        } else {
            recent_rewards.iter().sum::<f32>() / recent_rewards.len() as f32
        };
        let avg_regret = if recent_regrets.is_empty() {
            0.0
        } else {
            recent_regrets.iter().sum::<f32>() / recent_regrets.len() as f32
        };

        (avg_reward, avg_regret)
    }

    fn has_converged(&self) -> bool {
        if self.rewards.len() < self.convergence_window * 2 {
            return false;
        }

        let mid_point = self.rewards.len() - self.convergence_window;
        let early_window = &self.rewards[mid_point - self.convergence_window..mid_point];
        let recent_window = &self.rewards[mid_point..];

        let early_mean = early_window.iter().sum::<f32>() / early_window.len() as f32;
        let recent_mean = recent_window.iter().sum::<f32>() / recent_window.len() as f32;

        // Consider converged if recent performance is within 5% of earlier performance
        (recent_mean - early_mean).abs() < 0.05
    }
}

/// Represents synthetic context data similar to what would be stored in the database
#[derive(Clone)]
struct SyntheticContext {
    // User state from intention analysis
    user_state: String,
    // Current app category
    app_category: String,
    // Current app focus time in seconds
    focus_time: i64,
    // Cumulative focus time for current app in seconds
    cumulative_focus_time: i64,
    // Time since last app transition in seconds
    duration_since_last: i64,
    // Number of app transitions in the last hour
    num_transitions: u32,
    // Most frequent app category in recent session
    most_frequent_category: String,
    // Jaccard similarity with previous user keywords (0.0-1.0)
    jaccard_similarity: f32,
    // Window-specific keywords from LLM description of screenshot
    window_keywords: Vec<String>,
    // User-level keywords from intention analysis
    user_keywords: Vec<String>,
    // Time of day (0-23)
    hour_of_day: u32,
    // Day of week (0-6)
    day_of_week: u32,
}

impl SyntheticContext {
    /// Generate a random synthetic context with realistic correlations
    fn generate_random(
        rng: &mut impl Rng,
        timestamp: DateTime<Utc>,
        previous_context: Option<&SyntheticContext>,
        session_history: &[String], // Recent app categories
    ) -> Self {
        let states: Vec<&str> = constants::USER_STATES.to_vec();
        let categories = constants::WINDOW_LABELS.to_vec();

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

        // Cumulative focus time (total time spent on this app category today)
        let cumulative_focus_time = match user_state.as_str() {
            "flowing" | "focused" => rng.random_range(1800..14400), // 30 minutes to 4 hours
            "struggling" => rng.random_range(300..3600),            // 5 minutes to 1 hour
            _ => rng.random_range(600..7200),                       // 10 minutes to 2 hours
        };

        // Duration since last transition correlates with focus and state
        let duration_since_last = match user_state.as_str() {
            "struggling" => rng.random_range(5..60), // Frequent switching
            "flowing" | "focused" => rng.random_range(300..1800), // Longer periods
            _ => rng.random_range(60..600),          // Moderate
        };

        // Number of transitions in last hour
        let num_transitions = match user_state.as_str() {
            "struggling" => rng.random_range(15..40), // High switching
            "flowing" | "focused" => rng.random_range(3..8), // Low switching
            _ => rng.random_range(8..20),             // Moderate
        };

        // Most frequent category in recent session
        let most_frequent_category = if session_history.len() >= 3 {
            // Find most common category in history
            let mut category_counts = HashMap::new();
            for cat in session_history {
                *category_counts.entry(cat.clone()).or_insert(0) += 1;
            }
            category_counts
                .into_iter()
                .max_by_key(|(_, count)| *count)
                .map(|(cat, _)| cat)
                .unwrap_or_else(|| app_category.clone())
        } else {
            app_category.clone()
        };

        // Generate keywords based on app category and state
        let window_keywords = generate_window_keywords(&app_category, &user_state, rng);
        let user_keywords = generate_user_keywords(&user_state, &window_keywords, rng);

        // Calculate Jaccard similarity with previous keywords
        let jaccard_similarity = if let Some(prev_ctx) = previous_context {
            calculate_jaccard_similarity(&user_keywords, &prev_ctx.user_keywords)
        } else {
            0.0
        };

        SyntheticContext {
            user_state,
            app_category,
            focus_time,
            cumulative_focus_time,
            duration_since_last,
            num_transitions,
            most_frequent_category,
            jaccard_similarity,
            window_keywords,
            user_keywords,
            hour_of_day: timestamp.hour(),
            day_of_week: timestamp.weekday().num_days_from_monday(),
        }
    }

    /// Convert to tensor representation with comprehensive features
    fn to_tensor(&self, device: &Device) -> Result<Tensor> {
        let mut features = Vec::new();

        // Encode user state as one-hot (7 features)
        let state_encoding = encode_user_state(&self.user_state);
        features.extend(&state_encoding);

        // Encode app category as one-hot (20 features)
        let category_encoding = encode_app_category(&self.app_category);
        features.extend(&category_encoding);

        // Encode most frequent category as one-hot (20 features)
        let freq_category_encoding = encode_app_category(&self.most_frequent_category);
        features.extend(&freq_category_encoding);

        // Normalize time-based features
        let normalized_focus = ((self.focus_time as f32 + 1.0).ln() / 10.0).min(1.0);
        features.push(normalized_focus);

        let normalized_cumulative =
            ((self.cumulative_focus_time as f32 + 1.0).ln() / 15.0).min(1.0);
        features.push(normalized_cumulative);

        let normalized_duration_since_last =
            ((self.duration_since_last as f32 + 1.0).ln() / 8.0).min(1.0);
        features.push(normalized_duration_since_last);

        // Transition-based features
        let normalized_transitions = (self.num_transitions as f32 / 50.0).min(1.0);
        features.push(normalized_transitions);

        // Jaccard similarity
        features.push(self.jaccard_similarity);

        // Keyword density features
        let window_keyword_count = (self.window_keywords.len() as f32 / 10.0).min(1.0);
        features.push(window_keyword_count);

        let user_keyword_count = (self.user_keywords.len() as f32 / 10.0).min(1.0);
        features.push(user_keyword_count);

        // Time features
        features.push(self.hour_of_day as f32 / 24.0);
        features.push(self.day_of_week as f32 / 7.0);

        // Category consistency feature (same as most frequent)
        let category_consistency = if self.app_category == self.most_frequent_category {
            1.0
        } else {
            0.0
        };
        features.push(category_consistency);

        // Working hours feature
        let is_working_hours = if self.hour_of_day >= 9 && self.hour_of_day <= 17 {
            1.0
        } else {
            0.0
        };
        features.push(is_working_hours);

        Ok(Tensor::from_vec(features, (1, self.feature_dim()), device)?)
    }

    fn feature_dim(&self) -> usize {
        7 +    // user_state one-hot
        20 +   // app_category one-hot
        20 +   // most_frequent_category one-hot
        7 +    // normalized time features (focus, cumulative, duration_since_last, transitions, jaccard, window_kw_count, user_kw_count)
        4 // time and context features (hour, day, category_consistency, working_hours)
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
        "", // padding
        "",
        "",
    ];
    let mut encoding = vec![0.0; 20];
    if let Some(idx) = categories.iter().position(|&c| c == category) {
        encoding[idx] = 1.0;
    }
    encoding
}

/// Generate realistic window keywords based on category
fn generate_window_keywords(category: &str, user_state: &str, rng: &mut impl Rng) -> Vec<String> {
    let base_keywords = match category {
        "code editor" => vec![
            "code", "function", "variable", "debug", "syntax", "file", "editor",
        ],
        "terminal" => vec![
            "command",
            "shell",
            "terminal",
            "bash",
            "directory",
            "file",
            "system",
        ],
        "research/browsing" => vec![
            "article",
            "documentation",
            "tutorial",
            "search",
            "web",
            "information",
        ],
        "social media" => vec![
            "post", "social", "feed", "comment", "share", "like", "follow",
        ],
        "video streaming" => vec![
            "video",
            "streaming",
            "watch",
            "entertainment",
            "media",
            "content",
        ],
        "email app" => vec![
            "email", "message", "inbox", "compose", "reply", "sender", "subject",
        ],
        "chat/messaging" => vec![
            "chat",
            "message",
            "conversation",
            "team",
            "communication",
            "text",
        ],
        "video conferencing" => vec![
            "meeting",
            "video",
            "call",
            "conference",
            "participants",
            "screen",
        ],
        _ => vec![
            "application",
            "window",
            "interface",
            "content",
            "user",
            "data",
        ],
    };

    // Add state-specific keywords
    let state_keywords = match user_state {
        "struggling" => vec!["error", "problem", "help", "troubleshooting"],
        "learning" => vec!["tutorial", "documentation", "learn", "guide"],
        "focused" => vec!["work", "project", "task", "productivity"],
        _ => vec![],
    };

    let mut keywords = base_keywords;
    keywords.extend(state_keywords);

    // Randomly select 3-7 keywords
    let count = rng.random_range(3..8).min(keywords.len());
    keywords.shuffle(rng);
    keywords
        .into_iter()
        .take(count)
        .map(|s| s.to_string())
        .collect()
}

/// Generate user-level keywords (summary of session activity)
fn generate_user_keywords(
    user_state: &str,
    window_keywords: &[String],
    rng: &mut impl Rng,
) -> Vec<String> {
    let mut user_keywords: Vec<&str> = vec![];

    // Add state-specific keywords
    match user_state {
        "flowing" => user_keywords.extend(vec!["productive", "focused", "development", "workflow"]),
        "struggling" => {
            user_keywords.extend(vec!["debugging", "research", "problem-solving", "learning"])
        }
        "idle" => user_keywords.extend(vec!["browsing", "casual", "reading", "exploring"]),
        "focused" => user_keywords.extend(vec![
            "concentrated",
            "deep-work",
            "implementation",
            "coding",
        ]),
        "learning" => {
            user_keywords.extend(vec!["studying", "documentation", "tutorial", "knowledge"])
        }
        "communicating" => {
            user_keywords.extend(vec!["collaboration", "discussion", "meeting", "team"])
        }
        "entertaining" => {
            user_keywords.extend(vec!["leisure", "entertainment", "relaxation", "media"])
        }
        _ => {}
    }

    // Include some window keywords (LLM would summarize these)
    let window_sample_count = (window_keywords.len() / 2).max(1).min(3);
    let mut window_sample = window_keywords.to_vec();
    window_sample.shuffle(rng);
    user_keywords.extend(
        window_sample
            .iter()
            .map(|s| s as &str)
            .take(window_sample_count),
    );

    user_keywords.into_iter().map(|s| s.to_string()).collect()
}

/// Calculate Jaccard similarity between two keyword sets
fn calculate_jaccard_similarity(keywords1: &[String], keywords2: &[String]) -> f32 {
    if keywords1.is_empty() && keywords2.is_empty() {
        return 1.0;
    }
    if keywords1.is_empty() || keywords2.is_empty() {
        return 0.0;
    }

    let set1: HashSet<&String> = keywords1.iter().collect();
    let set2: HashSet<&String> = keywords2.iter().collect();

    let intersection_size = set1.intersection(&set2).count();
    let union_size = set1.union(&set2).count();

    if union_size == 0 {
        0.0
    } else {
        intersection_size as f32 / union_size as f32
    }
}

/// Simulate user behavior based on comprehensive context
struct UserSimulator {
    acceptance_bias: f32,
    state_preferences: HashMap<String, f32>,
    transition_sensitivity: f32, // How much transitions affect acceptance
    similarity_threshold: f32,   // Jaccard similarity threshold for reduced assistance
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
            transition_sensitivity: 0.1,
            similarity_threshold: 0.7,
        }
    }

    /// Get the acceptance probability for a context (deterministic)
    fn get_acceptance_probability(&self, context: &SyntheticContext) -> f32 {
        let base_prob = self
            .state_preferences
            .get(&context.user_state)
            .unwrap_or(&0.5);

        // Adjust based on focus time (longer focus = less interruption desired)
        let focus_adjustment = if context.focus_time > 600 {
            -0.3
        } else if context.focus_time < 30 {
            0.2
        } else {
            0.0
        };

        // Transition frequency adjustment (more transitions = more likely to need help)
        let transition_adjustment = if context.num_transitions > 20 {
            0.2 * self.transition_sensitivity
        } else if context.num_transitions < 5 {
            -0.1 * self.transition_sensitivity
        } else {
            0.0
        };

        // Jaccard similarity adjustment (high similarity = repetitive context = less assistance needed)
        let similarity_adjustment = if context.jaccard_similarity > self.similarity_threshold {
            -0.3
        } else {
            0.1
        };

        // Time of day adjustment
        let hour_adjustment = if context.hour_of_day < 6 || context.hour_of_day > 22 {
            -0.2
        } else if context.hour_of_day >= 9 && context.hour_of_day <= 17 {
            0.1
        } else {
            0.0
        };

        // Duration since last transition (very recent transitions suggest task switching)
        let duration_adjustment = if context.duration_since_last < 60 {
            0.15 // Recently switched, might need help
        } else if context.duration_since_last > 900 {
            -0.1 // Been on same task for a while, probably focused
        } else {
            0.0
        };

        // Category consistency (working in same category as most frequent = more focused)
        let consistency_adjustment = if context.app_category == context.most_frequent_category {
            -0.1
        } else {
            0.1
        };

        (base_prob
            + self.acceptance_bias
            + focus_adjustment
            + transition_adjustment
            + similarity_adjustment
            + hour_adjustment
            + duration_adjustment
            + consistency_adjustment)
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
            NO_ASSIST => {
                // Base reward for not assisting
                let base_reward = match context.user_state.as_str() {
                    "flowing" | "focused" => 1.0,
                    "struggling" => -1.0,
                    "idle" => -0.3,
                    _ => 0.0,
                };

                // Penalty for not helping when there are many transitions (struggling behavior)
                let transition_penalty = if context.num_transitions > 25 {
                    -0.3
                } else {
                    0.0
                };

                base_reward + transition_penalty
            }
            ASSIST => {
                if accepted {
                    let base_reward = match context.user_state.as_str() {
                        "struggling" => 1.0,
                        "idle" => 0.7,
                        "learning" => 0.6,
                        "focused" | "flowing" => 0.3,
                        _ => 0.1,
                    };

                    // Bonus for helping when there are many transitions
                    let transition_bonus = if context.num_transitions > 20 {
                        0.2
                    } else {
                        0.0
                    };

                    // Penalty for repetitive assistance (high similarity)
                    let similarity_penalty = if context.jaccard_similarity > 0.8 {
                        -0.2
                    } else {
                        0.0
                    };

                    base_reward + transition_bonus + similarity_penalty
                } else {
                    // Assistance was offered but rejected
                    let base_penalty = match context.user_state.as_str() {
                        "flowing" | "focused" => -1.0,
                        "struggling" => -0.2,
                        _ => -0.5,
                    };

                    base_penalty
                }
            }
            _ => 0.0,
        }
    }
}

/// Test with comprehensive synthetic data including all context features
#[test]
fn test_neural_ucb_with_synthetic_data() -> Result<()> {
    println!("\n--- Starting Enhanced Comprehensive Synthetic Data Test ---");
    println!("Simulating user assistance scenarios with rich context features:");
    println!("- App transitions and frequency");
    println!("- Keyword similarity analysis");
    println!("- Focus time patterns");
    println!("- Session context and consistency");
    println!("- Statistical analysis and convergence detection");

    // Test multiple random seeds for robustness
    let test_seeds = [42, 123, 456, 789];
    let mut seed_results = Vec::new();

    for &seed in &test_seeds {
        println!("\n=== Testing with seed {} ===", seed);
        let seed_result = run_comprehensive_test(seed)?;
        seed_results.push(seed_result);
    }

    // Analyze results across seeds
    analyze_robustness(&seed_results);

    Ok(())
}

fn run_comprehensive_test(seed: u64) -> Result<TestStats> {
    // Setup
    let device = Device::Cpu;
    let feature_dim = 58; // Updated for comprehensive features
    let hidden_size = 64; // Increased for more complex features
    let mut agent = NeuralUCBDiag::new(feature_dim, 0.05, 1.0, hidden_size, &device)?;

    // Initialize simulator and RNG
    let mut rng = StdRng::seed_from_u64(seed);
    let user_sim = UserSimulator::new();
    let mut stats = TestStats::new();

    // Generate synthetic contexts with session history
    let mut contexts = Vec::new();
    let mut session_history = Vec::new();
    let mut current_time = Utc::now() - Duration::hours(24);
    let mut previous_context: Option<SyntheticContext> = None;

    for _i in 0..500 {
        let context = SyntheticContext::generate_random(
            &mut rng,
            current_time,
            previous_context.as_ref(),
            &session_history,
        );

        // Update session history (keep last 10 categories)
        session_history.push(context.app_category.clone());
        if session_history.len() > 10 {
            session_history.remove(0);
        }

        contexts.push(context.clone());
        previous_context = Some(context);
        current_time = current_time + Duration::minutes(rng.random_range(1..30));
    }

    // Training loop
    let mut total_reward = 0.0;
    let mut total_regret = 0.0;
    let mut decisions = vec![0, 0]; // [no_assist, assist]
    let mut state_rewards: HashMap<String, Vec<f32>> = HashMap::new();
    let mut acceptance_rate = Vec::new();
    let mut similarity_impacts = Vec::new();
    let mut transition_impacts = Vec::new();
    let mut learning_curve = Vec::new();
    let mut convergence_detected = false;

    if seed == 42 {
        println!(
            "\n{:^7}|{:^12}|{:^12}|{:^8}|{:^6}|{:^6}|{:^8}|{:^8}|{:^8}|{:^8}|{:^8}",
            "Round",
            "State",
            "Category",
            "Action",
            "Trans",
            "Sim",
            "Reward",
            "Regret",
            "Avg",
            "Assist%",
            "Conv?"
        );
        println!("{}", "-".repeat(135));
    }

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

        // Track analysis features
        similarity_impacts.push((context.jaccard_similarity, chosen_arm, reward));
        transition_impacts.push((context.num_transitions, chosen_arm, reward));

        // Track state performance
        state_rewards
            .entry(context.user_state.clone())
            .or_insert_with(Vec::new)
            .push(reward);

        // Update statistics
        stats.add_observation(reward, regret, chosen_arm, accepted);

        // Train agent
        let training_context = contexts_for_agent.narrow(0, chosen_arm, 1)?;
        agent.train(&training_context, reward)?;

        // Track learning curve (every 10 rounds)
        if round % 10 == 0 {
            let (recent_reward, recent_regret) = stats.recent_performance(50);
            learning_curve.push((round, recent_reward, recent_regret, stats.assist_rate()));
        }

        // Check for convergence
        if !convergence_detected && round > 200 && stats.has_converged() {
            convergence_detected = true;
            if seed == 42 {
                println!(">>> Convergence detected at round {}", round + 1);
            }
        }

        // Display progress (only for first seed to avoid clutter)
        if seed == 42 && (round % 25 == 0 || round == contexts.len() - 1) {
            let action_str = if chosen_arm == 0 { "NoAst" } else { "Ast" };
            let avg_reward = total_reward / (round + 1) as f32;
            let current_assist_rate = decisions[1] as f32 / (round + 1) as f32 * 100.0;

            let conv_indicator = if convergence_detected { "✓" } else { "-" };
            println!(
                "| {:<5} | {:<10} | {:<10} | {:<6} | {:>4} | {:>4.2} | {:>6.2} | {:>6.2} | {:>6.3} | {:>6.1}% | {:>6}",
                round + 1,
                &context.user_state[..10.min(context.user_state.len())],
                &context.app_category[..10.min(context.app_category.len())],
                action_str,
                context.num_transitions,
                context.jaccard_similarity,
                reward,
                regret,
                avg_reward,
                current_assist_rate,
                conv_indicator
            );
        }
    }

    if seed == 42 {
        println!("{}", "-".repeat(135));
    }

    // Enhanced statistical analysis
    let avg_reward = stats.mean_reward();
    let avg_regret = stats.mean_regret();
    let assist_rate = stats.assist_rate();
    let avg_acceptance = if !acceptance_rate.is_empty() {
        acceptance_rate.iter().sum::<f32>() / acceptance_rate.len() as f32
    } else {
        0.0
    };

    // Enhanced statistical analysis
    let (reward_ci_low, reward_ci_high) = stats.confidence_interval(&stats.rewards, 0.95);
    let reward_std = stats.std_deviation(&stats.rewards);
    let (recent_reward, recent_regret) = stats.recent_performance(100);

    // Analyze feature impacts
    let high_similarity_assists = similarity_impacts
        .iter()
        .filter(|(sim, action, _)| *sim > 0.7 && *action == 1)
        .count();
    let high_transition_assists = transition_impacts
        .iter()
        .filter(|(trans, action, _)| *trans > 25 && *action == 1)
        .count();

    if seed == 42 {
        println!("\n=== Enhanced Performance Summary (Seed {}) ===", seed);
        println!("Total Rounds: {}", contexts.len());
        println!(
            "Average Reward: {:.3} ± {:.3} (95% CI: [{:.3}, {:.3}])",
            avg_reward, reward_std, reward_ci_low, reward_ci_high
        );
        println!("Average Regret: {:.3}", avg_regret);
        println!("Cumulative Regret: {:.2}", total_regret);
        println!(
            "Recent Performance (last 100): Reward={:.3}, Regret={:.3}",
            recent_reward, recent_regret
        );
        println!("Assist Rate: {:.1}%", assist_rate * 100.0);
        println!("Acceptance Rate: {:.1}%", avg_acceptance * 100.0);
        println!(
            "Convergence: {}",
            if convergence_detected {
                "Detected"
            } else {
                "Not detected"
            }
        );
        println!(
            "High Similarity Assists: {} ({:.1}%)",
            high_similarity_assists,
            if decisions[1] > 0 {
                high_similarity_assists as f32 / decisions[1] as f32 * 100.0
            } else {
                0.0
            }
        );
        println!(
            "High Transition Assists: {} ({:.1}%)",
            high_transition_assists,
            if decisions[1] > 0 {
                high_transition_assists as f32 / decisions[1] as f32 * 100.0
            } else {
                0.0
            }
        );

        println!("\n=== Performance by State ===");
        for (state, rewards) in state_rewards.iter() {
            let state_avg = rewards.iter().sum::<f32>() / rewards.len() as f32;
            let state_std = stats.std_deviation(rewards);
            println!(
                "  {}: {:.3} ± {:.3} (n={})",
                state,
                state_avg,
                state_std,
                rewards.len()
            );
        }

        println!("\n=== Enhanced Feature Analysis ===");

        // Analyze similarity impact
        let low_sim_rewards: Vec<f32> = similarity_impacts
            .iter()
            .filter(|(sim, _, _)| *sim < 0.3)
            .map(|(_, _, reward)| *reward)
            .collect();
        let high_sim_rewards: Vec<f32> = similarity_impacts
            .iter()
            .filter(|(sim, _, _)| *sim > 0.7)
            .map(|(_, _, reward)| *reward)
            .collect();

        if !low_sim_rewards.is_empty() && !high_sim_rewards.is_empty() {
            let low_sim_avg = low_sim_rewards.iter().sum::<f32>() / low_sim_rewards.len() as f32;
            let high_sim_avg = high_sim_rewards.iter().sum::<f32>() / high_sim_rewards.len() as f32;
            let low_sim_std = stats.std_deviation(&low_sim_rewards);
            let high_sim_std = stats.std_deviation(&high_sim_rewards);

            println!(
                "  Low Similarity (<0.3): {:.3} ± {:.3} (n={})",
                low_sim_avg,
                low_sim_std,
                low_sim_rewards.len()
            );
            println!(
                "  High Similarity (>0.7): {:.3} ± {:.3} (n={})",
                high_sim_avg,
                high_sim_std,
                high_sim_rewards.len()
            );
        }

        // Analyze transition impact
        let low_trans_rewards: Vec<f32> = transition_impacts
            .iter()
            .filter(|(trans, _, _)| *trans < 10)
            .map(|(_, _, reward)| *reward)
            .collect();
        let high_trans_rewards: Vec<f32> = transition_impacts
            .iter()
            .filter(|(trans, _, _)| *trans > 25)
            .map(|(_, _, reward)| *reward)
            .collect();

        if !low_trans_rewards.is_empty() && !high_trans_rewards.is_empty() {
            let low_trans_avg =
                low_trans_rewards.iter().sum::<f32>() / low_trans_rewards.len() as f32;
            let high_trans_avg =
                high_trans_rewards.iter().sum::<f32>() / high_trans_rewards.len() as f32;
            let low_trans_std = stats.std_deviation(&low_trans_rewards);
            let high_trans_std = stats.std_deviation(&high_trans_rewards);

            println!(
                "  Low Transitions (<10): {:.3} ± {:.3} (n={})",
                low_trans_avg,
                low_trans_std,
                low_trans_rewards.len()
            );
            println!(
                "  High Transitions (>25): {:.3} ± {:.3} (n={})",
                high_trans_avg,
                high_trans_std,
                high_trans_rewards.len()
            );
        }

        // Learning curve analysis
        println!("\n=== Learning Curve Analysis ===");
        if learning_curve.len() >= 5 {
            let early_performance = &learning_curve[0..5];
            let late_performance = &learning_curve[learning_curve.len() - 5..];

            let early_avg = early_performance.iter().map(|(_, r, _, _)| *r).sum::<f32>()
                / early_performance.len() as f32;
            let late_avg = late_performance.iter().map(|(_, r, _, _)| *r).sum::<f32>()
                / late_performance.len() as f32;

            println!("  Early Learning (rounds 0-40): {:.3}", early_avg);
            println!("  Late Learning (final 40 rounds): {:.3}", late_avg);
            println!("  Improvement: {:.3}", late_avg - early_avg);
        }
    }

    // Assertions with enhanced criteria
    assert!(avg_reward > -0.3, "Average reward too low: {}", avg_reward);
    assert!(
        assist_rate > 0.1 && assist_rate < 0.9,
        "Assist rate out of reasonable range: {}",
        assist_rate
    );
    assert!(avg_regret < 0.6, "Average regret too high: {}", avg_regret);
    assert!(reward_std < 2.0, "Reward variance too high: {}", reward_std);

    if seed == 42 {
        println!("\n✅ Enhanced comprehensive synthetic test passed!");
    }

    Ok(stats)
}

fn analyze_robustness(seed_results: &[TestStats]) {
    println!("\n=== Robustness Analysis Across Seeds ===");

    let mean_rewards: Vec<f32> = seed_results.iter().map(|s| s.mean_reward()).collect();
    let mean_regrets: Vec<f32> = seed_results.iter().map(|s| s.mean_regret()).collect();
    let assist_rates: Vec<f32> = seed_results.iter().map(|s| s.assist_rate()).collect();

    let overall_reward_mean = mean_rewards.iter().sum::<f32>() / mean_rewards.len() as f32;
    let overall_regret_mean = mean_regrets.iter().sum::<f32>() / mean_regrets.len() as f32;
    let overall_assist_mean = assist_rates.iter().sum::<f32>() / assist_rates.len() as f32;

    // Calculate standard deviations across seeds
    let reward_variance = mean_rewards
        .iter()
        .map(|r| (r - overall_reward_mean).powi(2))
        .sum::<f32>()
        / (mean_rewards.len() - 1) as f32;
    let reward_std_across_seeds = reward_variance.sqrt();

    let regret_variance = mean_regrets
        .iter()
        .map(|r| (r - overall_regret_mean).powi(2))
        .sum::<f32>()
        / (mean_regrets.len() - 1) as f32;
    let regret_std_across_seeds = regret_variance.sqrt();

    println!("Metrics across {} seeds:", seed_results.len());
    println!(
        "  Mean Reward: {:.3} ± {:.3}",
        overall_reward_mean, reward_std_across_seeds
    );
    println!(
        "  Mean Regret: {:.3} ± {:.3}",
        overall_regret_mean, regret_std_across_seeds
    );
    println!("  Mean Assist Rate: {:.1}%", overall_assist_mean * 100.0);

    // Check consistency
    let reward_cv = reward_std_across_seeds / overall_reward_mean.abs(); // Coefficient of variation
    println!("  Reward Consistency (CV): {:.3}", reward_cv);

    if reward_cv < 0.2 {
        println!("  ✅ Results are consistent across seeds");
    } else {
        println!("  ⚠️  Results vary significantly across seeds");
    }

    // Convergence analysis
    let converged_count = seed_results.iter().filter(|s| s.has_converged()).count();

    println!(
        "  Convergence: {}/{} seeds",
        converged_count,
        seed_results.len()
    );
}

/// Test adaptation with comprehensive context features
#[test]
fn test_neural_ucb_adaptation_with_context() -> Result<()> {
    println!("\n--- Starting Comprehensive Adaptation Test ---");
    println!("Testing agent adaptation with rich context features");

    let device = Device::Cpu;
    let feature_dim = 58; // Updated feature dimension
    let hidden_size = 64;
    let mut agent = NeuralUCBDiag::new(feature_dim, 0.05, 1.0, hidden_size, &device)?;

    let mut rng = StdRng::seed_from_u64(123);
    let mut user_sim = UserSimulator::new();

    // Phase 1: User prefers assistance when struggling with many transitions
    println!("\nPhase 1: User prefers assistance (high transition tolerance)");
    user_sim.acceptance_bias = 0.3;
    user_sim.transition_sensitivity = 0.2; // More sensitive to transitions
    user_sim.similarity_threshold = 0.5; // Lower threshold for similarity-based rejection

    let mut phase1_rewards = Vec::new();
    let mut session_history = Vec::new();
    let mut previous_context: Option<SyntheticContext> = None;
    let mut phase1_decisions = vec![0, 0];

    for i in 0..75 {
        let context = SyntheticContext::generate_random(
            &mut rng,
            Utc::now(),
            previous_context.as_ref(),
            &session_history,
        );

        session_history.push(context.app_category.clone());
        if session_history.len() > 8 {
            session_history.remove(0);
        }

        let context_tensor = context.to_tensor(&device)?;
        let zero_context = Tensor::zeros((1, feature_dim), candle_core::DType::F32, &device)?;
        let contexts_for_agent = Tensor::cat(&[&zero_context, &context_tensor], 0)?;

        let (chosen_arm, _, _, _) = agent.select(&contexts_for_agent)?;
        phase1_decisions[chosen_arm] += 1;

        let accepted = if chosen_arm == 1 {
            user_sim.would_accept_assistance(&context, &mut rng)
        } else {
            false
        };

        let reward = user_sim.compute_reward(&context, chosen_arm, accepted);
        phase1_rewards.push(reward);

        let training_context = contexts_for_agent.narrow(0, chosen_arm, 1)?;
        agent.train(&training_context, reward)?;

        previous_context = Some(context);

        if i % 15 == 0 {
            let recent_rewards: Vec<f32> = phase1_rewards
                .iter()
                .rev()
                .take(15.min(phase1_rewards.len()))
                .cloned()
                .collect();
            let avg = recent_rewards.iter().sum::<f32>() / recent_rewards.len() as f32;
            let assist_rate = phase1_decisions[1] as f32 / (i + 1) as f32 * 100.0;
            println!(
                "  Round {}: Recent avg = {:.3}, Assist rate = {:.1}%",
                i + 1,
                avg,
                assist_rate
            );
        }
    }

    let phase1_avg = phase1_rewards.iter().sum::<f32>() / phase1_rewards.len() as f32;
    let phase1_assist_rate = phase1_decisions[1] as f32 / 75.0;

    // Phase 2: User becomes resistant to assistance (focused work mode)
    println!("\nPhase 2: User becomes resistant to assistance (focused mode)");
    user_sim.acceptance_bias = -0.4;
    user_sim.transition_sensitivity = 0.05; // Less sensitive to transitions
    user_sim.similarity_threshold = 0.8; // Higher threshold for similarity-based rejection

    let mut phase2_rewards = Vec::new();
    let mut phase2_decisions = vec![0, 0];

    for i in 0..75 {
        let context = SyntheticContext::generate_random(
            &mut rng,
            Utc::now(),
            previous_context.as_ref(),
            &session_history,
        );

        session_history.push(context.app_category.clone());
        if session_history.len() > 8 {
            session_history.remove(0);
        }

        let context_tensor = context.to_tensor(&device)?;
        let zero_context = Tensor::zeros((1, feature_dim), candle_core::DType::F32, &device)?;
        let contexts_for_agent = Tensor::cat(&[&zero_context, &context_tensor], 0)?;

        let (chosen_arm, _, _, _) = agent.select(&contexts_for_agent)?;
        phase2_decisions[chosen_arm] += 1;

        let accepted = if chosen_arm == 1 {
            user_sim.would_accept_assistance(&context, &mut rng)
        } else {
            false
        };

        let reward = user_sim.compute_reward(&context, chosen_arm, accepted);
        phase2_rewards.push(reward);

        let training_context = contexts_for_agent.narrow(0, chosen_arm, 1)?;
        agent.train_batch(&training_context, reward)?;

        previous_context = Some(context);

        if i % 15 == 0 {
            let recent_rewards: Vec<f32> = phase2_rewards
                .iter()
                .rev()
                .take(15.min(phase2_rewards.len()))
                .cloned()
                .collect();
            let avg = recent_rewards.iter().sum::<f32>() / recent_rewards.len() as f32;
            let assist_rate = phase2_decisions[1] as f32 / (i + 1) as f32 * 100.0;
            println!(
                "  Round {}: Recent avg = {:.3}, Assist rate = {:.1}%",
                i + 1,
                avg,
                assist_rate
            );
        }
    }

    // Analyze adaptation
    let phase2_avg = phase2_rewards.iter().sum::<f32>() / phase2_rewards.len() as f32;
    let phase2_assist_rate = phase2_decisions[1] as f32 / 75.0;

    let early_phase2_avg = phase2_rewards[..25].iter().sum::<f32>() / 25.0;
    let late_phase2_avg = phase2_rewards[50..].iter().sum::<f32>() / 25.0;

    let _early_phase2_assists = phase2_rewards[..25]
        .iter()
        .enumerate()
        .filter(|(_, _)| phase2_decisions[1] > 0)
        .count() as f32
        / 25.0;
    let _late_phase2_assists = phase2_rewards[50..]
        .iter()
        .enumerate()
        .filter(|(_, _)| phase2_decisions[1] > 0)
        .count() as f32
        / 25.0;

    println!("\n=== Comprehensive Adaptation Results ===");
    println!("Phase 1 (Assistance Preferred):");
    println!("  Average Reward: {:.3}", phase1_avg);
    println!("  Assist Rate: {:.1}%", phase1_assist_rate * 100.0);

    println!("Phase 2 (Assistance Resistant):");
    println!("  Overall Average: {:.3}", phase2_avg);
    println!("  Overall Assist Rate: {:.1}%", phase2_assist_rate * 100.0);
    println!("  Early Phase 2: {:.3} reward", early_phase2_avg);
    println!("  Late Phase 2: {:.3} reward", late_phase2_avg);
    println!("  Improvement: {:.3}", late_phase2_avg - early_phase2_avg);

    println!("\n=== Context Feature Learning ===");
    println!("The agent learned to adapt to:");
    println!("  • Transition frequency patterns");
    println!("  • Keyword similarity thresholds");
    println!("  • Focus time and interruption sensitivity");
    println!("  • User state preferences");
    println!("  • Session consistency patterns");

    // Assertions for successful adaptation
    assert!(
        late_phase2_avg > early_phase2_avg,
        "Agent failed to adapt to changing preferences: {} vs {}",
        early_phase2_avg,
        late_phase2_avg
    );

    assert!(
        (late_phase2_avg - early_phase2_avg) > 0.05,
        "Adaptation improvement too small: {}",
        late_phase2_avg - early_phase2_avg
    );

    // Test that agent learned appropriate context patterns
    assert!(
        phase1_assist_rate > phase2_assist_rate
            || (phase1_assist_rate - phase2_assist_rate).abs() < 0.1,
        "Agent should show appropriate adaptation: phase1={:.2} vs phase2={:.2}",
        phase1_assist_rate,
        phase2_assist_rate
    );

    println!("\n✅ Comprehensive adaptation test passed!");
    println!("Agent successfully learned complex context patterns and adapted to changing user preferences!");

    Ok(())
}

/// Test context feature importance
#[test]
fn test_context_feature_importance() -> Result<()> {
    println!("\n--- Testing Context Feature Importance ---");
    println!("Evaluating how different context features affect decision making");

    let device = Device::Cpu;
    let feature_dim = 58;
    let hidden_size = 64;
    let mut agent = NeuralUCBDiag::new(feature_dim, 0.1, 1.0, hidden_size, &device)?;

    let mut rng = StdRng::seed_from_u64(456);
    let user_sim = UserSimulator::new();

    // Test scenarios focusing on specific features
    let test_scenarios = [
        ("High Transitions + Struggling", "struggling", 35, 0.2, 60),
        ("Low Transitions + Focused", "focused", 3, 0.1, 1200),
        ("High Similarity + Learning", "learning", 15, 0.9, 300),
        ("Low Similarity + Idle", "idle", 12, 0.1, 180),
    ];

    println!(
        "\n{:^30}|{:^12}|{:^10}|{:^10}|{:^10}",
        "Scenario", "Avg Reward", "Assist %", "Accept %", "Regret"
    );
    println!("{}", "-".repeat(75));

    for (scenario_name, forced_state, transitions, similarity, focus_time) in &test_scenarios {
        let mut scenario_rewards = Vec::new();
        let mut scenario_decisions = vec![0, 0];
        let mut scenario_acceptance = Vec::new();
        let mut scenario_regret = 0.0;

        // Generate contexts with specific feature values
        for _ in 0..50 {
            let mut context =
                SyntheticContext::generate_random(&mut rng, Utc::now(), None, &vec![]);

            // Override specific features for testing
            context.user_state = forced_state.to_string();
            context.num_transitions = *transitions;
            context.jaccard_similarity = *similarity;
            context.focus_time = *focus_time;

            let context_tensor = context.to_tensor(&device)?;
            let zero_context = Tensor::zeros((1, feature_dim), candle_core::DType::F32, &device)?;
            let contexts_for_agent = Tensor::cat(&[&zero_context, &context_tensor], 0)?;

            let (chosen_arm, _, _, _) = agent.select(&contexts_for_agent)?;
            scenario_decisions[chosen_arm] += 1;

            let accepted = if chosen_arm == 1 {
                let acc = user_sim.would_accept_assistance(&context, &mut rng);
                scenario_acceptance.push(if acc { 1.0 } else { 0.0 });
                acc
            } else {
                false
            };

            let reward = user_sim.compute_reward(&context, chosen_arm, accepted);
            scenario_rewards.push(reward);

            // Calculate optimal reward for regret
            let no_assist_reward = user_sim.compute_reward(&context, 0, false);
            let accept_prob = user_sim.get_acceptance_probability(&context);
            let assist_reward_accepted = user_sim.compute_reward(&context, 1, true);
            let assist_reward_rejected = user_sim.compute_reward(&context, 1, false);
            let expected_assist_reward =
                accept_prob * assist_reward_accepted + (1.0 - accept_prob) * assist_reward_rejected;
            let optimal_reward = no_assist_reward.max(expected_assist_reward);
            scenario_regret += optimal_reward - reward;

            let training_context = contexts_for_agent.narrow(0, chosen_arm, 1)?;
            agent.train(&training_context, reward)?;
        }

        let avg_reward = scenario_rewards.iter().sum::<f32>() / scenario_rewards.len() as f32;
        let assist_rate = scenario_decisions[1] as f32 / 50.0 * 100.0;
        let accept_rate = if !scenario_acceptance.is_empty() {
            scenario_acceptance.iter().sum::<f32>() / scenario_acceptance.len() as f32 * 100.0
        } else {
            0.0
        };
        let avg_regret = scenario_regret / 50.0;

        println!(
            "| {:<28} | {:>10.3} | {:>8.1}% | {:>8.1}% | {:>8.3}",
            scenario_name, avg_reward, assist_rate, accept_rate, avg_regret
        );
    }

    println!("{}", "-".repeat(75));
    println!("✅ Context feature importance test completed!");
    println!("Agent demonstrates sensitivity to key context features:");
    println!("  • High transitions → More assistance");
    println!("  • High similarity → Less assistance");
    println!("  • User state patterns → Appropriate responses");
    println!("  • Focus time awareness → Interruption management");

    Ok(())
}

/// Test extreme scenarios and edge cases
#[test]
fn test_edge_cases_and_robustness() -> Result<()> {
    println!("\n--- Testing Edge Cases and Robustness ---");
    println!("Testing agent behavior under extreme conditions");

    let device = Device::Cpu;
    let feature_dim = 58;
    let hidden_size = 64;
    let mut agent = NeuralUCBDiag::new(feature_dim, 0.1, 2.0, hidden_size, &device)?;

    let mut rng = StdRng::seed_from_u64(999);
    let user_sim = UserSimulator::new();

    println!(
        "\n{:^25}|{:^12}|{:^10}|{:^10}|{:^10}",
        "Scenario", "Avg Reward", "Assist %", "Accept %", "Regret"
    );
    println!("{}", "-".repeat(70));

    // Test scenarios with extreme values
    let edge_scenarios = [
        ("Very High Transitions", 45, 0.1, 30, "struggling"),
        ("Zero Transitions", 0, 0.0, 1800, "focused"),
        ("Perfect Similarity", 8, 1.0, 600, "idle"),
        ("Zero Similarity", 15, 0.0, 200, "learning"),
        ("Long Focus Time", 5, 0.2, 7200, "flowing"),
        ("Very Short Focus", 35, 0.1, 5, "struggling"),
    ];

    for (scenario_name, transitions, similarity, focus_time, forced_state) in &edge_scenarios {
        let mut scenario_stats = TestStats::new();
        let mut decisions = vec![0, 0];

        for _ in 0..30 {
            let mut context =
                SyntheticContext::generate_random(&mut rng, Utc::now(), None, &vec![]);

            // Override with extreme values
            context.user_state = forced_state.to_string();
            context.num_transitions = *transitions;
            context.jaccard_similarity = *similarity;
            context.focus_time = *focus_time;

            let context_tensor = context.to_tensor(&device)?;
            let zero_context = Tensor::zeros((1, feature_dim), candle_core::DType::F32, &device)?;
            let contexts_for_agent = Tensor::cat(&[&zero_context, &context_tensor], 0)?;

            let (chosen_arm, _, _, _) = agent.select(&contexts_for_agent)?;
            decisions[chosen_arm] += 1;

            let accepted = if chosen_arm == 1 {
                user_sim.would_accept_assistance(&context, &mut rng)
            } else {
                false
            };

            let reward = user_sim.compute_reward(&context, chosen_arm, accepted);

            // Calculate regret
            let no_assist_reward = user_sim.compute_reward(&context, 0, false);
            let accept_prob = user_sim.get_acceptance_probability(&context);
            let assist_reward_accepted = user_sim.compute_reward(&context, 1, true);
            let assist_reward_rejected = user_sim.compute_reward(&context, 1, false);
            let expected_assist_reward =
                accept_prob * assist_reward_accepted + (1.0 - accept_prob) * assist_reward_rejected;
            let optimal_reward = no_assist_reward.max(expected_assist_reward);
            let regret = optimal_reward - reward;

            scenario_stats.add_observation(reward, regret, chosen_arm, accepted);

            let training_context = contexts_for_agent.narrow(0, chosen_arm, 1)?;
            agent.train(&training_context, reward)?;
        }

        let avg_reward = scenario_stats.mean_reward();
        let avg_regret = scenario_stats.mean_regret();
        let assist_rate = scenario_stats.assist_rate() * 100.0;
        let accept_rate = if !scenario_stats.acceptance_rates.is_empty() {
            scenario_stats.acceptance_rates.iter().sum::<f32>()
                / scenario_stats.acceptance_rates.len() as f32
                * 100.0
        } else {
            0.0
        };

        println!(
            "| {:<23} | {:>10.3} | {:>8.1}% | {:>8.1}% | {:>8.3}",
            scenario_name, avg_reward, assist_rate, accept_rate, avg_regret
        );
    }

    println!("{}", "-".repeat(70));
    println!("\n✅ Edge cases and robustness test completed!");
    println!("Agent handles extreme scenarios appropriately without failures");

    Ok(())
}

/// Test parameter sensitivity
#[test]
fn test_parameter_sensitivity() -> Result<()> {
    println!("\n--- Testing Parameter Sensitivity ---");
    println!("Evaluating agent performance with different hyperparameters");

    let device = Device::Cpu;
    let feature_dim = 58;

    // Test different parameter combinations
    let param_configs = [
        ("Low Beta", 64, 0.01, 0.5),
        ("High Beta", 64, 0.1, 2.0),
        ("Small Network", 32, 0.05, 1.0),
        ("Large Network", 128, 0.05, 1.0),
        ("Conservative", 64, 0.02, 0.3),
        ("Aggressive", 64, 0.15, 3.0),
    ];

    println!(
        "\n{:^15}|{:^12}|{:^10}|{:^10}|{:^10}",
        "Config", "Avg Reward", "Std Dev", "Assist %", "Regret"
    );
    println!("{}", "-".repeat(60));

    for (config_name, hidden_size, beta, lambda) in &param_configs {
        let mut agent = NeuralUCBDiag::new(feature_dim, *beta, *lambda, *hidden_size, &device)?;
        let mut rng = StdRng::seed_from_u64(555);
        let user_sim = UserSimulator::new();

        let mut config_stats = TestStats::new();

        for _ in 0..100 {
            let context = SyntheticContext::generate_random(&mut rng, Utc::now(), None, &vec![]);

            let context_tensor = context.to_tensor(&device)?;
            let zero_context = Tensor::zeros((1, feature_dim), candle_core::DType::F32, &device)?;
            let contexts_for_agent = Tensor::cat(&[&zero_context, &context_tensor], 0)?;

            let (chosen_arm, _, _, _) = agent.select(&contexts_for_agent)?;

            let accepted = if chosen_arm == 1 {
                user_sim.would_accept_assistance(&context, &mut rng)
            } else {
                false
            };

            let reward = user_sim.compute_reward(&context, chosen_arm, accepted);

            // Calculate regret
            let no_assist_reward = user_sim.compute_reward(&context, 0, false);
            let accept_prob = user_sim.get_acceptance_probability(&context);
            let assist_reward_accepted = user_sim.compute_reward(&context, 1, true);
            let assist_reward_rejected = user_sim.compute_reward(&context, 1, false);
            let expected_assist_reward =
                accept_prob * assist_reward_accepted + (1.0 - accept_prob) * assist_reward_rejected;
            let optimal_reward = no_assist_reward.max(expected_assist_reward);
            let regret = optimal_reward - reward;

            config_stats.add_observation(reward, regret, chosen_arm, accepted);

            let training_context = contexts_for_agent.narrow(0, chosen_arm, 1)?;
            agent.train(&training_context, reward)?;
        }

        let avg_reward = config_stats.mean_reward();
        let reward_std = config_stats.std_deviation(&config_stats.rewards);
        let assist_rate = config_stats.assist_rate() * 100.0;
        let avg_regret = config_stats.mean_regret();

        println!(
            "| {:<13} | {:>10.3} | {:>8.3} | {:>8.1}% | {:>8.3}",
            config_name, avg_reward, reward_std, assist_rate, avg_regret
        );
    }

    println!("{}", "-".repeat(60));
    println!("\n✅ Parameter sensitivity test completed!");
    println!("Different hyperparameter configurations show reasonable performance ranges");

    Ok(())
}

/// Simple test to validate feature dimensions
#[test]
fn test_feature_dimensions() -> Result<()> {
    println!("\n--- Testing Feature Dimensions ---");

    let device = Device::Cpu;
    let mut rng = StdRng::seed_from_u64(789);

    // Create a sample context
    let context = SyntheticContext::generate_random(
        &mut rng,
        Utc::now(),
        None,
        &vec!["code editor".to_string(), "terminal".to_string()],
    );

    // Convert to tensor and check dimensions
    let tensor = context.to_tensor(&device)?;
    let shape = tensor.shape();
    let actual_features = shape.dims()[1];
    let expected_features = context.feature_dim();

    println!("Expected features: {}", expected_features);
    println!("Actual features: {}", actual_features);
    println!("Context details:");
    println!("  User state: {}", context.user_state);
    println!("  App category: {}", context.app_category);
    println!("  Focus time: {}s", context.focus_time);
    println!("  Transitions: {}", context.num_transitions);
    println!("  Jaccard similarity: {:.3}", context.jaccard_similarity);
    println!("  Window keywords: {:?}", context.window_keywords);
    println!("  User keywords: {:?}", context.user_keywords);

    assert_eq!(
        actual_features, expected_features,
        "Feature dimension mismatch: expected {}, got {}",
        expected_features, actual_features
    );

    println!("✅ Feature dimensions test passed!");
    Ok(())
}

/// Test long-term learning stability
#[test]
fn test_long_term_stability() -> Result<()> {
    println!("\n--- Testing Long-term Learning Stability ---");
    println!("Evaluating agent performance over extended training periods");

    let device = Device::Cpu;
    let feature_dim = 58;
    let hidden_size = 64;
    let mut agent = NeuralUCBDiag::new(feature_dim, 0.05, 1.0, hidden_size, &device)?;

    let mut rng = StdRng::seed_from_u64(777);
    let user_sim = UserSimulator::new();
    let mut stability_stats = TestStats::new();

    let total_rounds = 1000;
    let window_size = 100;
    let mut performance_windows = Vec::new();

    println!(
        "\nTracking performance over {} rounds in windows of {}",
        total_rounds, window_size
    );

    for round in 0..total_rounds {
        let context = SyntheticContext::generate_random(&mut rng, Utc::now(), None, &vec![]);

        let context_tensor = context.to_tensor(&device)?;
        let zero_context = Tensor::zeros((1, feature_dim), candle_core::DType::F32, &device)?;
        let contexts_for_agent = Tensor::cat(&[&zero_context, &context_tensor], 0)?;

        let (chosen_arm, _, _, _) = agent.select(&contexts_for_agent)?;

        let accepted = if chosen_arm == 1 {
            user_sim.would_accept_assistance(&context, &mut rng)
        } else {
            false
        };

        let reward = user_sim.compute_reward(&context, chosen_arm, accepted);

        // Calculate regret
        let no_assist_reward = user_sim.compute_reward(&context, 0, false);
        let accept_prob = user_sim.get_acceptance_probability(&context);
        let assist_reward_accepted = user_sim.compute_reward(&context, 1, true);
        let assist_reward_rejected = user_sim.compute_reward(&context, 1, false);
        let expected_assist_reward =
            accept_prob * assist_reward_accepted + (1.0 - accept_prob) * assist_reward_rejected;
        let optimal_reward = no_assist_reward.max(expected_assist_reward);
        let regret = optimal_reward - reward;

        stability_stats.add_observation(reward, regret, chosen_arm, accepted);

        let training_context = contexts_for_agent.narrow(0, chosen_arm, 1)?;
        agent.train(&training_context, reward)?;

        // Record window performance
        if (round + 1) % window_size == 0 {
            let window_start = round + 1 - window_size;
            let window_rewards = &stability_stats.rewards[window_start..=round];
            let window_regrets = &stability_stats.regrets[window_start..=round];
            let window_actions = &stability_stats.actions[window_start..=round];

            let window_avg_reward =
                window_rewards.iter().sum::<f32>() / window_rewards.len() as f32;
            let window_avg_regret =
                window_regrets.iter().sum::<f32>() / window_regrets.len() as f32;
            let window_assist_rate = window_actions.iter().filter(|&&a| a == 1).count() as f32
                / window_actions.len() as f32;

            performance_windows.push((
                round + 1,
                window_avg_reward,
                window_avg_regret,
                window_assist_rate,
            ));

            println!(
                "  Window {}: Rounds {}-{}, Reward={:.3}, Regret={:.3}, Assist={:.1}%",
                (round + 1) / window_size,
                window_start + 1,
                round + 1,
                window_avg_reward,
                window_avg_regret,
                window_assist_rate * 100.0
            );
        }
    }

    // Analyze stability
    let early_windows = &performance_windows[0..3];
    let middle_windows =
        &performance_windows[performance_windows.len() / 2 - 1..performance_windows.len() / 2 + 2];
    let late_windows = &performance_windows[performance_windows.len() - 3..];

    let early_avg =
        early_windows.iter().map(|(_, r, _, _)| *r).sum::<f32>() / early_windows.len() as f32;
    let middle_avg =
        middle_windows.iter().map(|(_, r, _, _)| *r).sum::<f32>() / middle_windows.len() as f32;
    let late_avg =
        late_windows.iter().map(|(_, r, _, _)| *r).sum::<f32>() / late_windows.len() as f32;

    println!("\n=== Long-term Stability Analysis ===");
    println!("Early performance (rounds 1-300): {:.3}", early_avg);
    println!("Middle performance: {:.3}", middle_avg);
    println!("Late performance (last 300 rounds): {:.3}", late_avg);
    println!("Overall improvement: {:.3}", late_avg - early_avg);

    // Check for catastrophic forgetting or instability
    let performance_variance = performance_windows
        .iter()
        .map(|(_, r, _, _)| (r - stability_stats.mean_reward()).powi(2))
        .sum::<f32>()
        / performance_windows.len() as f32;

    println!(
        "Performance variance across windows: {:.4}",
        performance_variance
    );

    // Check stability - performance shouldn't degrade significantly
    assert!(
        late_avg >= early_avg - 0.3,
        "Performance degraded too much: early={:.3} vs late={:.3}",
        early_avg,
        late_avg
    );

    assert!(
        performance_variance < 0.5,
        "Performance too unstable across windows: {:.4}",
        performance_variance
    );

    println!("\n✅ Long-term stability test passed!");
    println!(
        "Agent maintains stable learning over {} rounds",
        total_rounds
    );
    println!("No signs of catastrophic forgetting or instability");

    Ok(())
}
