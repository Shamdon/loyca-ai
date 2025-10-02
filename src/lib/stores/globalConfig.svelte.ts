import { debounce } from "$lib/utils";
import { invoke } from "@tauri-apps/api/core";

// Debounced function to save configuration changes
const debouncedSetConfig = debounce(async (key: string, value: string) => {
  await invoke("set_config_value", { key, value: value.trim() });
}, 500);

export class GlobalConfig {
  api_key = $state<string>("NONE");
  base_url = $state<string>("https://openrouter.ai/api");
  use_same_model = $state<boolean>(true);
  vision_model = $state<string>("baidu/ernie-4.5-vl-28b-a3b");
  chat_model = $state<string>("llama-3.1-8b-instruct");
  enable_background_tasks = $state<boolean>(false);
  screenshot_delay = $state<number>(10);
  user_intention_delay = $state<number>(15);

  constructor() {
    this.loadConfig();
  }

  async loadConfig() {
    const sqlGlobalConfig = await invoke<GlobalConfig>("get_global_config");

    if (sqlGlobalConfig.api_key) {
      this.api_key = sqlGlobalConfig.api_key;
    }
    if (sqlGlobalConfig.base_url) {
      this.base_url = sqlGlobalConfig.base_url;
    }
    if (sqlGlobalConfig.use_same_model) {
      this.use_same_model = String(sqlGlobalConfig.use_same_model) === "true";
    }
    if (sqlGlobalConfig.vision_model) {
      this.vision_model = sqlGlobalConfig.vision_model;
    }
    if (sqlGlobalConfig.chat_model) {
      this.chat_model = sqlGlobalConfig.chat_model;
    }
    if (sqlGlobalConfig.enable_background_tasks) {
      this.enable_background_tasks =
        String(sqlGlobalConfig.enable_background_tasks) === "true";
    }
    if (sqlGlobalConfig.screenshot_delay) {
      this.screenshot_delay = Number(sqlGlobalConfig.screenshot_delay);
    }
    if (sqlGlobalConfig.user_intention_delay) {
      this.user_intention_delay = Number(sqlGlobalConfig.user_intention_delay);
    }
  }

  async debounceSaveConfig(key: string, value: string) {
    await debouncedSetConfig(key, value);
  }
}

export const globalConfig = new GlobalConfig();
