import { invoke } from "@tauri-apps/api/core";

export async function getScreenshotOCR(): Promise<string> {
  try {
    const { lines } = await invoke<{ lines: string[] }>(
      "take_screenshot_and_process",
    );

    return lines.join("\n");
  } catch (error) {
    console.error("Failed to analyze user intention:", error);
    throw new Error(error as string);
  }
}
