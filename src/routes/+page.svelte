<script lang="ts">
    import type { GlobalConfig, WindowInfo } from "$lib/types";
    import { debounce, getAndLoadConfig } from "$lib/utils";
    import { invoke } from "@tauri-apps/api/core";
    import { onMount } from "svelte";
    import ConfigForm from "$lib/components/ConfigForm.svelte";
    import ActionPanel from "$lib/components/ActionPanel.svelte";
    import ResultDisplay from "$lib/components/ResultDisplay.svelte";
    import { ZeroShotClassificationService } from "$lib/services/zeroShotClassification";
    import { FeatureExtractionService } from "$lib/services/featureExtraction";

    let globalConfig = $state<GlobalConfig>({
        api_key: "NONE",
        base_url: "https://openrouter.ai/api",
        provider: "openrouter",
        model: "baidu/ernie-4.5-vl-28b-a3b",
        auto_screenshot: false,
        screenshot_delay: 5,
    });
    let customPrompt = $state("Tell me a joke");
    let selectedImagePath = $state("");
    let selectedImagePreview = $state("");
    let analysisResult = $state("");
    let isAnalyzing = $state(false);
    let error = $state("");
    let lastWindowInfo = $state<WindowInfo | null>(null);
    let autoScreenshotInterval = $state<number | null>(null);
    let zeroShotClassifier = new ZeroShotClassificationService();
    let featureExtractor = new FeatureExtractionService();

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
        try {
            await invoke("create_avatar_window");
        } catch (error) {
            console.error("Failed to create avatar window:", error);
        }

        await zeroShotClassifier.initWorker();
        await featureExtractor.initWorker();

        const results = await zeroShotClassifier.classify(
            ["horrible experience"],
            ["positive", "negative"],
        );
        console.log("RESULT", results);

        const feature = await featureExtractor.extractSingleFeature(
            "horrible experience",
        );
        console.log("FEATURES", feature);

        // // Cleanup listeners on component destroy
        // return () => {
        //     unlistenChunk();
        //     unlistenComplete();
        // };
    });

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
        if (globalConfig.auto_screenshot) {
            autoScreenshotInterval = setInterval(
                () => takeScreenshot("window"),
                Number(globalConfig.screenshot_delay) * 1000,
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
        <h1 class="text-4xl font-bold tracking-tight text-primary">Loyca.ai</h1>
        <p class="mt-2 text-lg text-muted-foreground">Your AI companion</p>
    </div>

    <div class="grid grid-cols-1 gap-8 lg:grid-cols-2 lg:items-start">
        <div class="space-y-6">
            <ConfigForm bind:globalConfig {debouncedSetConfig} />
            <ActionPanel onTakeScreenshot={(mode) => takeScreenshot(mode)} />
        </div>

        <div class="lg:sticky lg:top-8">
            <ResultDisplay
                {error}
                {selectedImagePreview}
                {selectedImagePath}
                {lastWindowInfo}
            />
        </div>
    </div>
</main>
