use std::collections::HashSet;

/// Statistics for tracking performance
#[derive(Debug, Clone)]
pub struct BanditStats {
    pub rewards: Vec<f32>,
    pub regrets: Vec<f32>,
    pub actions: Vec<usize>,
    pub acceptance_rates: Vec<f32>,
    pub convergence_window: usize,
}

impl BanditStats {
    pub fn new() -> Self {
        Self {
            rewards: Vec::new(),
            regrets: Vec::new(),
            actions: Vec::new(),
            acceptance_rates: Vec::new(),
            convergence_window: 50,
        }
    }

    pub fn add_observation(&mut self, reward: f32, regret: f32, action: usize, accepted: bool) {
        self.rewards.push(reward);
        self.regrets.push(regret);
        self.actions.push(action);
        self.acceptance_rates.push(if accepted { 1.0 } else { 0.0 });
    }

    pub fn mean_reward(&self) -> f32 {
        if self.rewards.is_empty() {
            0.0
        } else {
            self.rewards.iter().sum::<f32>() / self.rewards.len() as f32
        }
    }

    pub fn mean_regret(&self) -> f32 {
        if self.regrets.is_empty() {
            0.0
        } else {
            self.regrets.iter().sum::<f32>() / self.regrets.len() as f32
        }
    }

    pub fn std_deviation(&self, values: &[f32]) -> f32 {
        if values.len() < 2 {
            return 0.0;
        }
        let mean = values.iter().sum::<f32>() / values.len() as f32;
        let variance =
            values.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / (values.len() - 1) as f32;
        variance.sqrt()
    }

    pub fn confidence_interval(&self, values: &[f32], confidence: f32) -> (f32, f32) {
        if values.is_empty() {
            return (0.0, 0.0);
        }
        let mean = values.iter().sum::<f32>() / values.len() as f32;
        let std_dev = self.std_deviation(values);
        let z_score = if confidence == 0.95 { 1.96 } else { 1.645 }; // 95% or 90%
        let margin = z_score * std_dev / (values.len() as f32).sqrt();
        (mean - margin, mean + margin)
    }

    pub fn assist_rate(&self) -> f32 {
        if self.actions.is_empty() {
            0.0
        } else {
            self.actions.iter().filter(|&&a| a == 1).count() as f32 / self.actions.len() as f32
        }
    }

    pub fn recent_performance(&self, window: usize) -> (f32, f32) {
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

    pub fn has_converged(&self) -> bool {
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

/// Calculate Jaccard similarity between two keyword sets
pub fn calculate_jaccard_similarity(keywords1: &[String], keywords2: &[String]) -> f32 {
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

/////////////////////////
//// SIMULATION ONLY ////
////////////////////////

/// Generate realistic window keywords based on category
#[cfg(test)]
mod simulation_utils {
    use crate::constants;
    use rand::prelude::*;
    use rand::Rng;
    pub fn generate_window_keywords(
        category: &str,
        user_state: &str,
        rng: &mut impl Rng,
    ) -> Vec<String> {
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
    pub fn generate_user_keywords(
        user_state: &str,
        window_keywords: &[String],
        rng: &mut impl Rng,
    ) -> Vec<String> {
        let mut user_keywords: Vec<&str> = vec![];

        // Add state-specific keywords
        match user_state {
            "flowing" => {
                user_keywords.extend(vec!["productive", "focused", "development", "workflow"])
            }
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

    /// Generate synthetic user intention embedding based on state and keywords
    pub fn generate_synthetic_intention_embedding(
        user_state: &str,
        user_keywords: &[String],
        rng: &mut impl Rng,
    ) -> Vec<f32> {
        let mut embedding = vec![0.0; constants::EMBEDDING_SIZE];

        // Create base patterns for different user states
        let state_base_values = match user_state {
            "flowing" => vec![0.8, -0.2, 0.6, 0.4, -0.1],
            "struggling" => vec![-0.5, 0.7, -0.3, 0.2, 0.8],
            "idle" => vec![0.1, 0.1, -0.6, -0.4, 0.2],
            "focused" => vec![0.9, -0.8, 0.5, 0.7, -0.3],
            "learning" => vec![0.3, 0.4, 0.8, -0.2, 0.6],
            "communicating" => vec![-0.2, 0.5, 0.3, 0.8, -0.4],
            "entertaining" => vec![-0.7, -0.5, -0.2, 0.3, 0.9],
            _ => vec![0.0, 0.0, 0.0, 0.0, 0.0],
        };

        // Fill embedding with state-based pattern repeated and varied
        for (i, value) in embedding.iter_mut().enumerate() {
            let base_idx = i % state_base_values.len();
            let base_value = state_base_values[base_idx];

            // Add some noise and keyword influence
            let noise = rng.random::<f32>() * 0.3 - 0.15; // -0.15 to 0.15
            let keyword_influence = if !user_keywords.is_empty() {
                let keyword_hash = user_keywords[i % user_keywords.len()].len() as f32 * 0.01;
                (keyword_hash * 0.2).sin() * 0.1
            } else {
                0.0
            };

            *value = (base_value + noise + keyword_influence).tanh(); // Keep in reasonable range
        }

        // Normalize to unit vector (common for embeddings)
        let magnitude: f32 = embedding.iter().map(|x| x * x).sum::<f32>().sqrt();
        if magnitude > 0.0 {
            for value in embedding.iter_mut() {
                *value /= magnitude;
            }
        }

        embedding
    }
}

#[cfg(test)]
pub use simulation_utils::*;
