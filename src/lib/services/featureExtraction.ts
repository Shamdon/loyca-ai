export interface FeatureExtractionResult {
  text: string;
  embedding: number[] | null;
  error?: string;
  index: number;
}

export interface FeatureExtractionOutput {
  embeddings: FeatureExtractionResult[];
  completed: boolean;
}

export class FeatureExtractionService {
  private worker: Worker | null = null;
  private isReady = false;
  private currentModel: string | null = null;
  private dtype: string | null = null;
  private progress: number = 0;

  async initWorker({
    model = "onnx-community/all-MiniLM-L6-v2-ONNX",
    dtype = "q4",
  }: {
    model?: string;
    dtype?: string;
  } = {}) {
    // If worker exists and same model is loaded, return early
    if (
      this.worker &&
      this.isReady &&
      this.currentModel === model &&
      this.dtype === dtype
    ) {
      return;
    }

    this.currentModel = model;
    this.dtype = dtype;

    // Clean up existing worker if different model
    if (this.worker && this.currentModel !== model) {
      this.cleanup();
    }

    this.worker = new Worker("/feature-extraction-worker.js", {
      type: "module",
    });

    return new Promise<void>((resolve, reject) => {
      if (!this.worker) return reject(new Error("Failed to create worker"));

      this.worker.onmessage = (event) => {
        const { status, output } = event.data;

        if (status === "ready") {
          this.isReady = true;
          resolve();
        } else if (status === "error") {
          reject(new Error(output));
        } else if (status === "loading") {
          if (
            output.progress &&
            typeof output.file === "string" &&
            output.file.startsWith("onnx")
          ) {
            this.progress = output.progress;
          }
        }
      };

      this.worker.onerror = (error) => {
        reject(error);
      };

      // Initialize with the model
      this.worker.postMessage({
        type: "load",
        model,
        dtype,
      });
    });
  }

  async extractFeatures(texts: string[]): Promise<FeatureExtractionOutput> {
    if (!this.worker || !this.isReady) {
      throw new Error("Worker not ready. Call initWorker() first.");
    }

    if (!Array.isArray(texts) || texts.length === 0) {
      throw new Error("texts must be a non-empty array");
    }

    return new Promise((resolve, reject) => {
      if (!this.worker) return reject(new Error("Worker not available"));

      let finalOutput: FeatureExtractionOutput | null = null;

      this.worker.onmessage = (event) => {
        const { status, output } = event.data;

        if (status === "output") {
          finalOutput = output;
        } else if (status === "ready") {
          if (finalOutput) {
            resolve(finalOutput);
          } else {
            reject(new Error("No output received"));
          }
        } else if (status === "error") {
          reject(new Error(output));
        }
      };

      this.worker.postMessage({
        type: "extract",
        texts,
        config: { pooling: "mean", normalize: true },
        model: this.currentModel,
        dtype: this.dtype,
      });
    });
  }

  async extractSingleFeature(text: string): Promise<FeatureExtractionResult> {
    const result = await this.extractFeatures([text]);

    if (result.embeddings.length === 0) {
      throw new Error("No embeddings returned");
    }

    return result.embeddings[0];
  }

  cleanup() {
    if (this.worker) {
      this.worker.terminate();
      this.worker = null;
      this.isReady = false;
      this.currentModel = null;
    }
  }

  isWorkerReady(): boolean {
    return this.isReady;
  }

  getCurrentModel(): string | null {
    return this.currentModel;
  }

  getCurrentDtype(): string | null {
    return this.dtype;
  }

  getProgress(): number {
    return this.progress;
  }
}

export const featureExtractor = new FeatureExtractionService();
