export interface ZeroShotClassificationResult {
  text: string;
  labels: string[];
  scores: number[];
  error?: string;
  index: number;
}

export interface ZeroShotClassificationOutput {
  classifications: ZeroShotClassificationResult[];
  completed: boolean;
}

export class ZeroShotClassificationService {
  private worker: Worker | null = null;
  private isReady = false;
  private currentModel: string | null = null;
  private loadingCallback?: (loadingInfo: any) => void;
  private dtype: string | null = null;

  async initWorker(
    model: string = "MoritzLaurer/deberta-v3-xsmall-zeroshot-v1.1-all-33",
    dtype: string = "q8",
    onLoading?: (loadingInfo: any) => void,
  ) {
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

    this.loadingCallback = onLoading;

    this.worker = new Worker("/zero-shot-clf-worker.js", {
      type: "module",
    });

    return new Promise<void>((resolve, reject) => {
      if (!this.worker) return reject(new Error("Failed to create worker"));

      this.worker.onmessage = (event) => {
        const { status, output } = event.data;

        if (status === "ready") {
          this.isReady = true;
          this.currentModel = model;
          resolve();
        } else if (status === "error") {
          reject(new Error(output));
        } else if (status === "loading" && this.loadingCallback) {
          this.loadingCallback(output);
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

  async classify(
    texts: string[],
    labels: string[],
  ): Promise<ZeroShotClassificationOutput> {
    if (!this.worker || !this.isReady) {
      throw new Error("Worker not ready. Call initWorker() first.");
    }

    if (!Array.isArray(texts) || texts.length === 0) {
      throw new Error("texts must be a non-empty array");
    }

    if (!Array.isArray(labels) || labels.length === 0) {
      throw new Error("labels must be a non-empty array");
    }

    return new Promise((resolve, reject) => {
      if (!this.worker) return reject(new Error("Worker not available"));

      let finalOutput: ZeroShotClassificationOutput | null = null;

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
        } else if (status === "loading" && this.loadingCallback) {
          this.loadingCallback(output);
        }
      };

      this.worker.postMessage({
        type: "classify",
        texts,
        labels,
        model: this.currentModel,
        dtype: this.dtype,
      });
    });
  }

  async classifySingle(
    text: string,
    labels: string[],
  ): Promise<ZeroShotClassificationResult> {
    const result = await this.classify([text], labels);

    if (result.classifications.length === 0) {
      throw new Error("No classifications returned");
    }

    return result.classifications[0];
  }

  cleanup() {
    if (this.worker) {
      this.worker.terminate();
      this.worker = null;
      this.isReady = false;
      this.currentModel = null;
      this.loadingCallback = undefined;
      this.dtype = null;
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
}
