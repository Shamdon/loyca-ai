/* eslint-disable no-restricted-globals */
import { pipeline } from "https://cdn.jsdelivr.net/npm/@huggingface/transformers@latest";

class MyZeroShotClassificationPipeline {
  static task = "zero-shot-classification";
  static instance = null;

  static async getInstance(model, dtype = "fp32", progress_callback = null) {
    try {
      // Try WebGPU first
      this.instance = await pipeline(this.task, model, {
        dtype,
        device: "webgpu",
        progress_callback,
      });
      return this.instance;
    } catch (webgpuError) {
      // Fallback to WASM if WebGPU fails
      if (progress_callback) {
        progress_callback({
          status: "fallback",
          message: "WebGPU failed, falling back to WASM",
        });
      }
      try {
        this.instance = await pipeline(this.task, model, {
          dtype,
          device: "wasm",
          progress_callback,
        });
        return this.instance;
      } catch (wasmError) {
        throw new Error(
          `Both WebGPU and WASM failed. WebGPU error: ${webgpuError.message}. WASM error: ${wasmError.message}`,
        );
      }
    }
  }
}

// Listen for messages from the main thread
self.addEventListener("message", async (event) => {
  try {
    const { type, model, dtype, texts, labels } = event.data;

    if (!model) {
      self.postMessage({
        status: "error",
        output: "No model provided",
      });
      return;
    }

    // Retrieve the pipeline. This will download the model if not already cached.
    const classifier = await MyZeroShotClassificationPipeline.getInstance(
      model,
      dtype,
      (x) => {
        self.postMessage({ status: "loading", output: x });
      },
    );

    console.log(type, model, dtype);

    if (type === "load") {
      self.postMessage({
        status: "ready",
        output: `Model ${model}, dtype ${dtype} loaded`,
      });
      return;
    }

    if (type === "classify") {
      if (
        !texts ||
        !labels ||
        !Array.isArray(texts) ||
        !Array.isArray(labels)
      ) {
        self.postMessage({
          status: "error",
          output: "Invalid texts or labels provided",
        });
        return;
      }

      const classifications = [];

      // Process each text
      for (let i = 0; i < texts.length; i++) {
        const text = texts[i];

        if (!text || typeof text !== "string") {
          classifications.push({
            text: text || "",
            labels: [],
            scores: [],
            error: "Invalid text input",
            index: i,
          });
          continue;
        }

        try {
          // Split text by lines and process each line
          const lines = text.split("\n").filter((line) => line.trim());

          if (lines.length === 0) {
            classifications.push({
              text: text,
              labels: [],
              scores: [],
              error: "Empty text",
              index: i,
            });
            continue;
          }

          const lineToClassify = lines[0].trim();

          const result = await classifier(lineToClassify, labels, {
            hypothesis_template: "This text is about {}.",
            multi_label: true,
          });

          // Transform the result to match our interface
          classifications.push({
            text: text,
            labels: result.labels || [],
            scores: result.scores || [],
            error: undefined,
            index: i,
          });
        } catch (error) {
          classifications.push({
            text: text,
            labels: [],
            scores: [],
            error: error.message || "Classification failed",
            index: i,
          });
        }
      }

      // Send the batch result
      self.postMessage({
        status: "output",
        output: {
          classifications,
          completed: true,
        },
      });

      self.postMessage({ status: "ready" });
    }
  } catch (error) {
    self.postMessage({
      status: "error",
      output: error.message || "An error occurred during processing",
    });
  }
});
