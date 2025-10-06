import { invoke } from "@tauri-apps/api/core";
import type { UserIntentionHistory } from "$lib/types";

export async function analyzeUserIntention(
  timeWindowMinutes?: number,
): Promise<UserIntentionHistory> {
  try {
    const result = await invoke<UserIntentionHistory>(
      "analyze_user_intention_command",
      {
        timeWindowMinutes: timeWindowMinutes || 15,
        fromTest: false,
      },
    );

    return result;
  } catch (error) {
    console.error("Failed to analyze user intention:", error);
    throw new Error(error as string);
  }
}

export async function getUserIntentions(
  limit?: number,
): Promise<UserIntentionHistory[]> {
  try {
    const result = await invoke<UserIntentionHistory[]>(
      "get_user_intentions_command",
      {
        limit: limit || 10,
      },
    );

    return result;
  } catch (error) {
    console.error("Failed to get user intentions:", error);
    throw new Error(error as string);
  }
}

export async function startIntentionAnalysis(
  intervalMinutes?: number,
): Promise<string> {
  try {
    const result = await invoke<string>("start_intention_analysis_command", {
      intervalMinutes: intervalMinutes || 15,
    });

    return result;
  } catch (error) {
    console.error("Failed to start intention analysis:", error);
    throw new Error(error as string);
  }
}
