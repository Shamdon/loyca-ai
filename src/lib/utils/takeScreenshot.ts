import type { Screenshot, WindowInfo } from "$lib/types";
import { invoke } from "@tauri-apps/api/core";

export async function takeScreenshot(
  type: "fullscreen" | "window",
): Promise<{ screenshot: Screenshot | null; error: string }> {
  try {
    const error = "";

    const screenshot = await invoke<Screenshot>("take_screenshot", {
      screenType: type,
    });
    const imagePath = `Screenshot (${type})`;

    return { screenshot, error };
  } catch (err) {
    const error = `Failed to take ${type} screenshot: ${err}`;
    return {
      screenshot: null,
      error,
    };
  }
}
