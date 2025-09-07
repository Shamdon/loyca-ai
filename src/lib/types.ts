export interface WindowInfo {
  title: string;
  process_name: string;
  pid: number;
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface Screenshot {
  imageId: number;
  imagePreview: string;
  imagePath: string;
  error: string;
  windowInfo: WindowInfo | null;
}

export interface LlmResponse {
  description: string;
  userIntention: string;
  label: string;
  score: number;
  error: string;
  imagePreview: string;
}
