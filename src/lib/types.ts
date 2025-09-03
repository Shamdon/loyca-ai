export interface WindowInfo {
  title: string;
  process_name: string;
  pid: number;
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface GlobalConfig {
  api_key: string;
  base_url: string;
  model: string;
  provider: string;
  auto_screenshot: string | boolean;
  screenshot_delay: string | number;
}
