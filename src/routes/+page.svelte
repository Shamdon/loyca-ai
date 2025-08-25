<script lang="ts">
    import type { WindowInfo } from "$lib/types";
    import { invoke } from "@tauri-apps/api/core";
    import { listen } from "@tauri-apps/api/event";
    import { open } from "@tauri-apps/plugin-dialog";
    // import { register } from "@tauri-apps/plugin-global-shortcut";
    // import { listen } from "@tauri-apps/api/event";
    import { onMount } from "svelte";

    let screenshotDelay = $state<number>(5); // seconds

    let apiKey = $state("NONE");
    let url = $state("http://127.0.0.1:1234"); // https://openrouter.ai/api"
    let model = $state("qwen/qwen2.5-vl-7b");
    let selectedImagePath = $state("");
    let selectedImagePreview = $state("");
    let customPrompt = $state("What is the user trying to do?");
    let analysisResult = $state("");
    let isAnalyzing = $state(false);
    let error = $state("");
    let screenshotMode = $state("manual"); // "manual", "auto-analyze"
    let autoScreenshotEnabled = $state(false);
    let autoScreenshotInterval = $state<number | null>(null);
    let avatarWindowCreated = $state(false);
    let messageToAvatar = $state("");
    let isSendingMessage = $state(false);
    let lastWindowInfo = $state<WindowInfo | null>(null);

    onMount(async () => {
        await invoke("create_avatar_window");
        avatarWindowCreated = true;
        toggleAutoScreenshot();

        const unlistenChunk = await listen<string>(
            "analysis-chunk",
            async (event) => {
                analysisResult += event.payload;
                await invoke("send_message_to_avatar", {
                    message: analysisResult,
                });
            },
        );

        const unlistenComplete = await listen("analysis-complete", async () => {
            await invoke("send_message_to_avatar", {
                message: analysisResult,
            });
            isAnalyzing = false;
        });
    });

    async function selectImage() {
        try {
            const selected = await open({
                filters: [
                    {
                        name: "Image",
                        extensions: ["png", "jpg", "jpeg", "gif", "webp"],
                    },
                ],
            });

            if (selected && typeof selected === "string") {
                selectedImagePath = selected;
                selectedImagePreview = `file://${selected}`;
            }
        } catch (err) {
            error = "Failed to select image: " + err;
        }
    }

    async function analyzeImage(stream: boolean) {
        if ((!selectedImagePath && !selectedImagePreview) || !apiKey.trim()) {
            error = "Please select an image and enter your API key";
            return;
        }

        isAnalyzing = true;
        error = "";
        analysisResult = "";

        let finalPrompt =
            customPrompt.trim() || "What is the screenshot about?";
        if (lastWindowInfo) {
            finalPrompt += `\n\nWindows metadata:\nTitle: ${lastWindowInfo.title}\nProcess Name: ${lastWindowInfo.process_name}`;
        }

        console.log("Final prompt:", finalPrompt);

        try {
            // Use selectedImagePreview (data URL) if available, otherwise use selectedImagePath (file path)
            const imageInput = selectedImagePreview || selectedImagePath;
            const result = await invoke<string>("analyze_image", {
                stream,
                imageInput: imageInput,
                url: url.trim(),
                apiKey: apiKey.trim(),
                model: model.trim(),
                prompt: finalPrompt,
            });

            if (!stream) {
                analysisResult = result;
                isAnalyzing = false;
            }
        } catch (err) {
            error = "Analysis failed: " + err;
        } finally {
            isAnalyzing = false;
        }
    }

    async function takeScreenshot(type: string) {
        try {
            error = "";

            if (type === "window") {
                lastWindowInfo = await invoke("get_active_window_info");
            } else {
                lastWindowInfo = null;
            }

            const screenshotData = await invoke<string>("take_screenshot", {
                screenType: type,
            });

            selectedImagePreview = screenshotData;
            selectedImagePath = `Screenshot (${type})`;

            // If auto-analyze mode is enabled and we have an API key, analyze immediately
            if (screenshotMode === "auto-analyze" && apiKey.trim()) {
                await analyzeImage(true);
            }
        } catch (err) {
            error = `Failed to take ${type} screenshot: ${err}`;
        }
    }

    function clearResults() {
        selectedImagePath = "";
        selectedImagePreview = "";
        analysisResult = "";
        error = "";
    }

    function toggleAutoScreenshot() {
        if (autoScreenshotEnabled) {
            // Start automatic screenshots
            autoScreenshotInterval = setInterval(async () => {
                try {
                    await takeScreenshot("window");
                } catch (err) {
                    console.error("Auto screenshot failed:", err);
                    error = `Auto screenshot failed: ${err}`;
                }
            }, screenshotDelay * 1000);
        } else {
            // Stop automatic screenshots
            if (autoScreenshotInterval) {
                clearInterval(autoScreenshotInterval);
                autoScreenshotInterval = null;
            }
        }
    }

    // Cleanup interval on component destruction
    $effect(() => {
        return () => {
            if (autoScreenshotInterval) {
                clearInterval(autoScreenshotInterval);
            }
        };
    });

    async function sendMessageToAvatar() {
        if (!messageToAvatar.trim() || !avatarWindowCreated) {
            error =
                "Please enter a message and ensure avatar window is created";
            return;
        }

        isSendingMessage = true;
        error = "";

        try {
            await invoke("send_message_to_avatar", {
                message: messageToAvatar.trim(),
            });
            messageToAvatar = "";
        } catch (err) {
            error = "Failed to send message: " + err;
        } finally {
            isSendingMessage = false;
        }
    }
</script>

<main class="container">
    <h1>AI Image Analyzer</h1>
    <p>Upload an image and get AI-powered descriptions using multimodal LLM</p>

    <div class="form-section">
        <div class="input-group">
            <label for="api-key">OpenRouter API Key:</label>
            <input
                id="api-key"
                type="password"
                placeholder="Enter your OpenRouter API key..."
                bind:value={apiKey}
            />
            <small
                >Get your API key from <a
                    href="https://openrouter.ai"
                    target="_blank">OpenRouter.ai</a
                ></small
            >
        </div>

        <div class="input-group">
            <label for="url">Url:</label>
            <input
                id="url"
                type="text"
                placeholder="Enter OpenAI-compatible URL..."
                bind:value={url}
            />
        </div>

        <div class="input-group">
            <label for="model">Model:</label>
            <input
                id="model"
                type="text"
                placeholder="Enter your OpenRouter model..."
                bind:value={model}
            />
            <small
                >Get your model from <a
                    href="https://openrouter.ai"
                    target="_blank">OpenRouter.ai</a
                ></small
            >
        </div>

        <div class="input-group">
            <label for="prompt">Custom Prompt (optional):</label>
            <input
                id="prompt"
                type="text"
                placeholder="What is in this image?"
                bind:value={customPrompt}
            />
        </div>

        <div class="shortcuts-section">
            <div class="screenshot-mode">
                <label for="screenshot-mode">Screenshot Mode:</label>
                <select id="screenshot-mode" bind:value={screenshotMode}>
                    <option value="manual">Manual Analysis</option>
                    <option value="auto-analyze">Auto-Analyze</option>
                </select>
                <small
                    >Auto-analyze will immediately send screenshots to AI for
                    analysis</small
                >
            </div>

            <div class="auto-screenshot-section">
                <div class="auto-screenshot-toggle">
                    <label class="toggle-label">
                        <input
                            type="checkbox"
                            bind:checked={autoScreenshotEnabled}
                            onchange={toggleAutoScreenshot}
                        />
                        <span class="toggle-text"
                            >Auto Screenshot (Every {screenshotDelay}s)</span
                        >
                    </label>
                </div>
                <small class="auto-screenshot-description">
                    Automatically captures active window every {screenshotDelay}
                    seconds
                </small>
            </div>
        </div>

        <div class="image-section">
            <div class="action-buttons">
                <button class="select-btn" onclick={selectImage}>
                    📁 Select Image
                </button>
                <button
                    class="screenshot-btn"
                    onclick={() => takeScreenshot("fullscreen")}
                >
                    🖥️ Full Screen
                </button>
                <button
                    class="screenshot-btn"
                    onclick={() => takeScreenshot("window")}
                >
                    🪟 Window
                </button>
            </div>

            {#if selectedImagePreview}
                <div class="image-preview">
                    <img src={selectedImagePreview} alt="" />
                    <p class="image-path">
                        {selectedImagePath}
                    </p>
                    <p class="image-path">
                        {lastWindowInfo
                            ? lastWindowInfo.title +
                              "-" +
                              lastWindowInfo.process_name
                            : ""}
                    </p>
                </div>
            {/if}
        </div>

        <div class="message-section">
            <h3>Send Message to Avatar</h3>
            <div class="message-input-group">
                <input
                    type="text"
                    placeholder="Type a message to send to avatar..."
                    bind:value={messageToAvatar}
                    disabled={!avatarWindowCreated || isSendingMessage}
                    onkeydown={(e) =>
                        e.key === "Enter" && sendMessageToAvatar()}
                />
                <button
                    class="send-message-btn"
                    onclick={sendMessageToAvatar}
                    disabled={!messageToAvatar.trim() ||
                        !avatarWindowCreated ||
                        isSendingMessage}
                >
                    {isSendingMessage ? "📤 Sending..." : "💬 Send"}
                </button>
            </div>
            <div class="avatar-status">
                {#if avatarWindowCreated}
                    <span class="status-enabled">✅ Avatar Window Active</span>
                {:else}
                    <span class="status-disabled"
                        >❌ Avatar Window Not Created</span
                    >
                {/if}
            </div>
        </div>

        <div class="action-section">
            <button
                class="analyze-btn"
                onclick={() => analyzeImage(true)}
                disabled={(!selectedImagePath && !selectedImagePreview) ||
                    !apiKey.trim() ||
                    isAnalyzing}
            >
                {isAnalyzing ? "🔄 Analyzing..." : "🔍 Analyze Image"}
            </button>

            {#if selectedImagePath || selectedImagePreview || analysisResult || error}
                <button class="clear-btn" onclick={clearResults}>
                    🗑️ Clear
                </button>
            {/if}
        </div>
    </div>

    {#if error}
        <div class="error">
            ❌ {error}
        </div>
    {/if}

    {#if analysisResult}
        <div class="result">
            <h3>AI Analysis Result:</h3>
            <div class="result-content">
                {analysisResult}
            </div>
        </div>
    {/if}
</main>

<style>
    :root {
        font-family: Inter, Avenir, Helvetica, Arial, sans-serif;
        font-size: 16px;
        line-height: 24px;
        font-weight: 400;
        color: #0f0f0f;
        background-color: #f6f6f6;
        font-synthesis: none;
        text-rendering: optimizeLegibility;
        -webkit-font-smoothing: antialiased;
        -moz-osx-font-smoothing: grayscale;
        -webkit-text-size-adjust: 100%;
    }

    .container {
        max-width: 800px;
        margin: 0 auto;
        padding: 2rem;
        display: flex;
        flex-direction: column;
        gap: 1.5rem;
    }

    h1 {
        text-align: center;
        color: #2563eb;
        margin-bottom: 0.5rem;
    }

    .container > p {
        text-align: center;
        color: #6b7280;
        margin-bottom: 2rem;
    }

    .form-section {
        background: white;
        padding: 2rem;
        border-radius: 12px;
        box-shadow: 0 4px 6px rgba(0, 0, 0, 0.05);
        display: flex;
        flex-direction: column;
        gap: 1.5rem;
    }

    .input-group {
        display: flex;
        flex-direction: column;
        gap: 0.5rem;
    }

    label {
        font-weight: 600;
        color: #374151;
    }

    input {
        padding: 0.75rem;
        border: 2px solid #e5e7eb;
        border-radius: 8px;
        font-size: 1rem;
        transition: border-color 0.2s;
    }

    input:focus {
        outline: none;
        border-color: #2563eb;
    }

    small {
        color: #6b7280;
        font-size: 0.875rem;
    }

    small a {
        color: #2563eb;
        text-decoration: none;
    }

    small a:hover {
        text-decoration: underline;
    }

    .image-section {
        display: flex;
        flex-direction: column;
        gap: 1rem;
        align-items: center;
    }

    .action-buttons {
        display: flex;
        gap: 1rem;
        justify-content: center;
        flex-wrap: wrap;
    }

    .select-btn {
        padding: 0.75rem 1.5rem;
        background: #f3f4f6;
        border: 2px dashed #d1d5db;
        border-radius: 8px;
        cursor: pointer;
        font-size: 1rem;
        transition: all 0.2s;
    }

    .select-btn:hover {
        background: #e5e7eb;
        border-color: #9ca3af;
    }

    .screenshot-btn {
        padding: 0.75rem 1.5rem;
        background: #3b82f6;
        color: white;
        border: none;
        border-radius: 8px;
        cursor: pointer;
        font-size: 1rem;
        transition: all 0.2s;
    }

    .screenshot-btn:hover {
        background: #2563eb;
    }

    .shortcuts-section {
        background: #f8fafc;
        padding: 1.5rem;
        border-radius: 8px;
        border: 1px solid #e2e8f0;
    }

    .status-enabled {
        color: #059669;
        font-weight: 600;
    }

    .status-disabled {
        color: #dc2626;
        font-weight: 600;
    }

    .screenshot-mode {
        display: flex;
        flex-direction: column;
        gap: 0.5rem;
    }

    .screenshot-mode select {
        padding: 0.5rem;
        border: 1px solid #d1d5db;
        border-radius: 4px;
        font-size: 0.875rem;
    }

    .auto-screenshot-section {
        margin-top: 1rem;
        padding-top: 1rem;
        border-top: 1px solid #e2e8f0;
    }

    .auto-screenshot-toggle {
        display: flex;
        flex-direction: column;
        gap: 0.5rem;
        margin-bottom: 0.5rem;
    }

    .toggle-label {
        display: flex;
        align-items: center;
        gap: 0.5rem;
        cursor: pointer;
        font-size: 0.875rem;
        font-weight: 500;
    }

    .toggle-label input[type="checkbox"] {
        width: 1rem;
        height: 1rem;
        cursor: pointer;
    }

    .toggle-text {
        color: #374151;
    }

    .auto-screenshot-description {
        color: #6b7280;
        font-size: 0.875rem;
    }

    .image-preview {
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 0.5rem;
        max-width: 100%;
    }

    .image-preview img {
        max-width: 400px;
        max-height: 300px;
        border-radius: 8px;
        object-fit: contain;
        box-shadow: 0 4px 8px rgba(0, 0, 0, 0.1);
    }

    .image-path {
        font-size: 0.875rem;
        color: #6b7280;
        word-break: break-all;
        text-align: center;
    }

    .action-section {
        display: flex;
        gap: 1rem;
        justify-content: center;
    }

    .analyze-btn {
        padding: 0.75rem 2rem;
        background: #2563eb;
        color: white;
        border: none;
        border-radius: 8px;
        font-size: 1rem;
        font-weight: 600;
        cursor: pointer;
        transition: background 0.2s;
    }

    .analyze-btn:hover:not(:disabled) {
        background: #1d4ed8;
    }

    .analyze-btn:disabled {
        background: #9ca3af;
        cursor: not-allowed;
    }

    .clear-btn {
        padding: 0.75rem 1.5rem;
        background: #ef4444;
        color: white;
        border: none;
        border-radius: 8px;
        font-size: 1rem;
        cursor: pointer;
        transition: background 0.2s;
    }

    .clear-btn:hover {
        background: #dc2626;
    }

    .error {
        background: #fef2f2;
        color: #dc2626;
        padding: 1rem;
        border-radius: 8px;
        border: 1px solid #fecaca;
    }

    .result {
        background: #f0fdf4;
        padding: 1.5rem;
        border-radius: 8px;
        border: 1px solid #bbf7d0;
    }

    .result h3 {
        margin: 0 0 1rem 0;
        color: #166534;
    }

    .result-content {
        color: #166534;
        line-height: 1.6;
        white-space: pre-wrap;
    }

    @media (prefers-color-scheme: dark) {
        :root {
            color: #f6f6f6;
            background-color: #1f2937;
        }

        .form-section {
            background: #374151;
        }

        input {
            background: #4b5563;
            border-color: #6b7280;
            color: #f6f6f6;
        }

        input:focus {
            border-color: #3b82f6;
        }

        .select-btn {
            background: #4b5563;
            border-color: #6b7280;
            color: #f6f6f6;
        }

        .select-btn:hover {
            background: #6b7280;
        }

        .screenshot-btn {
            background: #1e40af;
        }

        .screenshot-btn:hover {
            background: #1e3a8a;
        }

        .shortcuts-section {
            background: #1e293b;
            border-color: #334155;
        }

        .screenshot-mode select {
            background: #374151;
            color: #f9fafb;
            border-color: #4b5563;
        }

        .auto-screenshot-section {
            border-top-color: #4b5563;
        }

        .toggle-text {
            color: #f9fafb;
        }

        .auto-screenshot-description {
            color: #9ca3af;
        }

        .error {
            background: #450a0a;
            color: #fca5a5;
            border-color: #991b1b;
        }

        .result {
            background: #064e3b;
            border-color: #065f46;
        }

        .result h3 {
            color: #6ee7b7;
        }

        .result-content {
            color: #a7f3d0;
        }
    }

    .message-section {
        background: #f8fafc;
        padding: 1.5rem;
        border-radius: 8px;
        border: 1px solid #e2e8f0;
    }

    .message-section h3 {
        margin: 0 0 1rem 0;
        color: #1e293b;
        font-size: 1.1rem;
    }

    .message-input-group {
        display: flex;
        gap: 0.75rem;
        margin-bottom: 0.75rem;
        align-items: stretch;
    }

    .message-input-group input {
        flex: 1;
        padding: 0.75rem;
        border: 2px solid #e5e7eb;
        border-radius: 8px;
        font-size: 1rem;
    }

    .message-input-group input:focus {
        outline: none;
        border-color: #2563eb;
    }

    .message-input-group input:disabled {
        background: #f3f4f6;
        cursor: not-allowed;
    }

    .send-message-btn {
        padding: 0.75rem 1.5rem;
        background: #10b981;
        color: white;
        border: none;
        border-radius: 8px;
        cursor: pointer;
        font-size: 1rem;
        font-weight: 600;
        transition: background 0.2s;
        white-space: nowrap;
    }

    .send-message-btn:hover:not(:disabled) {
        background: #059669;
    }

    .send-message-btn:disabled {
        background: #9ca3af;
        cursor: not-allowed;
    }

    .avatar-status {
        font-size: 0.875rem;
    }

    @media (prefers-color-scheme: dark) {
        .message-section {
            background: #1e293b;
            border-color: #334155;
        }

        .message-section h3 {
            color: #f1f5f9;
        }

        .message-input-group input {
            background: #374151;
            border-color: #4b5563;
            color: #f6f6f6;
        }

        .message-input-group input:focus {
            border-color: #3b82f6;
        }

        .message-input-group input:disabled {
            background: #4b5563;
        }

        .send-message-btn {
            background: #059669;
        }

        .send-message-btn:hover:not(:disabled) {
            background: #047857;
        }
    }
</style>
