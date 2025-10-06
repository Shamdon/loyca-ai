export interface WindowInfo {
  title: string;
  process_name: string;
  pid: number;
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface AppData {
  pid: number;
  process_name: string;
  focus_time: number;
  total_focus_time: number;
  created_at: string;
  updated_at: string;
  title: string;
}

export interface WindowInfoData {
  app_pid: number;
  title: string;
  process_name: string;
  focus_time: number;
  screenshot_url: string;
  llm_description: string;
  llm_keywords: string;
  llm_category: string;
  created_at: string;
  description_embedding: number[];
}

export interface Screenshot {
  app_pid: number;
  title: string;
  process_name: string;
  focus_time: number;
  screenshot_url: string;
  llm_description: string;
  llm_keywords: string;
  llm_category: string;
  created_at: string;
}

export interface LlmResponse {
  description: string;
  keywords: string;
  category: string;
  error: string;
  imagePreview: string;
}

export interface UserIntentionHistory {
  id?: number;
  llm_user_intention: string;
  llm_user_state: string;
  llm_keywords?: string;
  created_at: string;
}

export interface EmbeddingServiceInfo {
  model_id: string;
  revision: string;
  device: string;
  is_ready: boolean;
}

export interface OcrServiceInfo {
  is_ready: boolean;
  models_loaded: boolean;
}

export interface EmbeddingRequest {
  text: string;
  normalize?: boolean;
}

export interface EmbeddingResponse {
  embeddings: number[];
  dimension: number;
}

export interface BanditStat {
  id?: number;
  user_state: string;
  reward: number;
  to_assist: boolean;
  user_action: string;
  created_at: string;
}

export interface McpServerConfig {
  name: string;
  protocol: "stdio" | "streamable" | "sse";
  command?: string;
  args?: string[];
  envs?: Record<string, string>;
  url?: string;
}

export interface McpTool {
  server: string;
  name: string;
  description: string;
  enabled: boolean;
}
