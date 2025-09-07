import type { Screenshot, WindowInfo } from "$lib/types";
import { invoke } from "@tauri-apps/api/core";

export async function takeScreenshot(
  type: "fullscreen" | "window",
): Promise<Screenshot> {
  try {
    const error = "";
    const windowInfo: WindowInfo | null =
      type === "window" ? await invoke("get_active_window_info") : null;
    const [imagePreview, imageId] = await invoke<[string, number]>(
      "take_screenshot",
      {
        screenType: type,
      },
    );
    const imagePath = `Screenshot (${type})`;

    return {
      windowInfo,
      imagePreview,
      imagePath,
      imageId,
      error,
    };
  } catch (err) {
    const error = `Failed to take ${type} screenshot: ${err}`;
    return {
      windowInfo: null,
      imagePreview: "",
      imagePath: "",
      imageId: -1,
      error,
    };
  }
}
