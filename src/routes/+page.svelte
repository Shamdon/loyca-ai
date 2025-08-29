<script lang="ts">
    import type { GlobalConfig, WindowInfo } from "$lib/types";
    import { debounce, getAndLoadConfig } from "$lib/utils";
    import { invoke } from "@tauri-apps/api/core";
    import { listen } from "@tauri-apps/api/event";
    import { onMount } from "svelte";
    import ConfigForm from "$lib/components/ConfigForm.svelte";
    import ActionPanel from "$lib/components/ActionPanel.svelte";
    import ResultDisplay from "$lib/components/ResultDisplay.svelte";

    // State Management (Svelte 5 Runes)
    let globalConfig = $state<GlobalConfig>({
        api_key: "NONE",
        base_url: "http://127.0.0.1:1234",
        provider: "openai-compatible",
        model: "qwen/qwen2.5-vl-7b",
    });
    let customPrompt = $state("Tell me a joke");
    let screenshotDelay = $state(10); // seconds
    let selectedImagePath = $state("");
    let selectedImagePreview = $state("");
    let analysisResult = $state("");
    let isAnalyzing = $state(false);
    let error = $state("");
    let screenshotMode = $state<"manual" | "auto-analyze">("manual");
    let autoScreenshotEnabled = $state(false);
    let lastWindowInfo = $state<WindowInfo | null>(null);
    let autoScreenshotInterval = $state<number | null>(null);

    // Debounced function to save configuration changes
    const debouncedSetConfig = debounce(async (key: string, value: string) => {
        await invoke("set_config_value", { key, value: value.trim() });
        // Special handling for provider change to auto-update base_url
        if (key === "provider") {
            const newBaseUrl =
                value === "openai-compatible"
                    ? "http://127.0.0.1:1234"
                    : "https://openrouter.ai/api";
            globalConfig.base_url = newBaseUrl;
            await invoke("set_config_value", {
                key: "base_url",
                value: newBaseUrl,
            });
        }
    }, 500);

    // Effect to handle provider URL changes reactively
    $effect(() => {
        if (globalConfig?.provider === "openai-compatible") {
            globalConfig.base_url = "http://127.0.0.1:1234";
        } else if (globalConfig?.provider === "openrouter") {
            globalConfig.base_url = "https://openrouter.ai/api";
        }
    });

    // Lifecycle and Listeners
    onMount(async () => {
        await getAndLoadConfig(globalConfig);
        await invoke("create_avatar_window");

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
            await invoke("send_message_to_avatar", { message: analysisResult });
            isAnalyzing = false;
        });

        // // Cleanup listeners on component destroy
        // return () => {
        //     unlistenChunk();
        //     unlistenComplete();
        // };
    });

    // Core Functions
    async function callModel(stream: boolean) {
        isAnalyzing = true;
        error = "";
        analysisResult = "";

        try {
            const result = await invoke<string>("call_model", {
                prompt: customPrompt.trim() || "Tell me a joke",
                stream,
            });
            if (!stream) {
                analysisResult = result;
            }
        } catch (err) {
            error = `Analysis failed: ${err}`;
        } finally {
            isAnalyzing = false;
        }
    }

    async function takeScreenshot(type: "fullscreen" | "window") {
        try {
            error = "";
            lastWindowInfo =
                type === "window"
                    ? await invoke("get_active_window_info")
                    : null;
            selectedImagePreview = await invoke<string>("take_screenshot", {
                screenType: type,
            });
            selectedImagePath = `Screenshot (${type})`;
            if (screenshotMode === "auto-analyze") {
                await callModel(true);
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

    // Toggles and manages the automatic screenshot interval
    function toggleAutoScreenshot() {
        if (autoScreenshotEnabled) {
            autoScreenshotInterval = setInterval(
                () => takeScreenshot("window"),
                screenshotDelay * 1000,
            );
        } else if (autoScreenshotInterval) {
            clearInterval(autoScreenshotInterval);
            autoScreenshotInterval = null;
        }
    }

    // Reactive effect to manage the interval when the checkbox state changes
    $effect(() => {
        toggleAutoScreenshot();
        // Cleanup function for when the component is destroyed or dependencies change
        return () => {
            if (autoScreenshotInterval) {
                clearInterval(autoScreenshotInterval);
            }
        };
    });
</script>

<main class="container mx-auto max-w-4xl space-y-8 p-4 md:p-8">
    <div class="text-center">
        <h1 class="text-4xl font-bold tracking-tight text-primary">
            AI Image Analyzer
        </h1>
        <p class="mt-2 text-lg text-muted-foreground">
            Get AI-powered descriptions of your screen using multimodal LLMs.
        </p>
    </div>

    <div class="grid grid-cols-1 gap-8 lg:grid-cols-2 lg:items-start">
        <div class="space-y-6">
            <ConfigForm
                bind:globalConfig
                {debouncedSetConfig}
                bind:customPrompt
            />
            <ActionPanel
                bind:screenshotMode
                bind:autoScreenshotEnabled
                {isAnalyzing}
                hasContent={!!(selectedImagePath || analysisResult || error)}
                onTakeScreenshot={(mode) => takeScreenshot(mode)}
                onAnalyze={() => callModel(true)}
                onClear={clearResults}
            />
        </div>

        <div class="lg:sticky lg:top-8">
            <ResultDisplay
                {error}
                {analysisResult}
                {selectedImagePreview}
                {selectedImagePath}
                {lastWindowInfo}
            />
        </div>
    </div>
</main>
