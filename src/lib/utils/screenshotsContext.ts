import { invoke } from "@tauri-apps/api/core";

export async function getScreenshotsContext(
  timeWindowMinutes?: number,
): Promise<string> {
  try {
    const result = await invoke<string>("screenshots_context", {
      timeWindowMinutes: timeWindowMinutes || null,
    });

    return result;
  } catch (error) {
    console.error("Failed to analyze user intention:", error);
    throw new Error(error as string);
  }
}
