pub mod few_shot;
pub mod user_intention;

pub use few_shot::get_few_shot_messages;
pub use user_intention::{
    analyze_current_user_intention, analyze_user_intention_command, extract_user_intention_at_time,
    get_recent_user_intentions, get_user_intentions_command, save_user_intention_history,
    start_automatic_intention_analysis, start_intention_analysis_command,
};
