import type { WindowInfo } from "$lib/types";
import { invoke } from "@tauri-apps/api/core";

export async function takeScreenshot(type: "fullscreen" | "window") {
  try {
    const error = "";
    const lastWindowInfo: WindowInfo | null =
      type === "window" ? await invoke("get_active_window_info") : null;
    const selectedImagePreview: string = await invoke<string>(
      "take_screenshot",
      {
        screenType: type,
      },
    );
    const selectedImagePath = `Screenshot (${type})`;

    return { lastWindowInfo, selectedImagePreview, selectedImagePath, error };
  } catch (err) {
    const error = `Failed to take ${type} screenshot: ${err}`;
    return {
      lastWindowInfo: null,
      selectedImagePreview: "",
      selectedImagePath: "",
      error,
    };
  }
}
