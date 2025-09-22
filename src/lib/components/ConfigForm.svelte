<script lang="ts">
    import { Label } from "$lib/components/ui/label";
    import { Input } from "$lib/components/ui/input";
    import * as Card from "$lib/components/ui/card";
    import * as Select from "$lib/components/ui/select";
    import { Slider } from "$lib/components/ui/slider";
    import { Switch } from "$lib/components/ui/switch";
    import { Progress } from "$lib/components/ui/progress";
    import { globalConfig } from "$lib/stores/globalConfig.svelte";
    // import { zeroShotClassifier } from "$lib/services/zeroShotClassification";
    import { onMount } from "svelte";
    import { listen } from "@tauri-apps/api/event";
    import type { EmbeddingServiceInfo } from "$lib/types";
    import { invoke } from "@tauri-apps/api/core";

    let zeroShotReady = $state(false);
    let zeroShotProgress = $state(0);

    let featureExtractorProgress = $state(0);
    let featureExtractorInfo = $state<EmbeddingServiceInfo>({
        model_id: "Unknown",
        revision: "Unknown",
        is_ready: false,
        device: "CPU",
    });

    onMount(async () => {
        invoke("init_embedding_service");

        // Listen for embedding status updates
        const unlistenEmbeddingStatus = await listen(
            "embedding-status",
            (event: { payload: number }) => {
                const progress = event.payload;
                featureExtractorProgress = progress;
                if (progress === 100) {
                    invoke<EmbeddingServiceInfo>("embedding_service_info").then(
                        (info) => {
                            featureExtractorInfo = info;
                        },
                    );
                }
            },
        );

        invoke<EmbeddingServiceInfo>("embedding_service_info").then((info) => {
            featureExtractorInfo = info;
        });
    });
</script>

<Card.Root>
    <Card.Header>
        <Card.Title>Configuration</Card.Title>
        <Card.Description
            >Set up your AI provider and model details.</Card.Description
        >
    </Card.Header>
    <Card.Content class="space-y-4">
        <div class="grid w-full items-center gap-1.5">
            <Label for="provider">Provider</Label>
            <Select.Root
                type="single"
                bind:value={globalConfig.provider}
                onValueChange={(v) => {
                    if (v) globalConfig.debounceSaveConfig("provider", v);
                }}
            >
                <Select.Trigger id="provider" placeholder="Select a provider"
                    >{globalConfig.provider == "openai-compatible"
                        ? "OpenAI-compatible"
                        : "OpenRouter"}</Select.Trigger
                >
                <Select.Content>
                    <Select.Item value="openai-compatible"
                        >OpenAI-compatible</Select.Item
                    >
                    <Select.Item value="openrouter">OpenRouter</Select.Item>
                </Select.Content>
            </Select.Root>
        </div>

        <div class="grid w-full items-center gap-1.5">
            <Label for="api-key">API Key</Label>
            <Input
                id="api-key"
                type="password"
                placeholder="Enter your API key..."
                bind:value={globalConfig.api_key}
                oninput={(e) =>
                    globalConfig.debounceSaveConfig(
                        "api_key",
                        e.currentTarget.value,
                    )}
            />
        </div>

        {#if globalConfig.provider === "openai-compatible"}
            <div class="grid w-full items-center gap-1.5">
                <Label for="url">API URL</Label>
                <Input
                    id="url"
                    type="text"
                    placeholder="http://127.0.0.1:1234"
                    bind:value={globalConfig.base_url}
                    oninput={(e) =>
                        globalConfig.debounceSaveConfig(
                            "base_url",
                            e.currentTarget.value,
                        )}
                />
            </div>
        {/if}

        <div class="grid w-full items-center gap-1.5">
            <Label for="model">Model</Label>
            <Input
                id="model"
                type="text"
                placeholder="e.g., qwen/qwen2.5-vl-7b"
                bind:value={globalConfig.model}
                oninput={(e) =>
                    globalConfig.debounceSaveConfig(
                        "model",
                        e.currentTarget.value,
                    )}
            />
        </div>

        <div
            class="flex flex-col gap-y-4 items-center justify-center space-x-2 rounded-lg border p-4"
        >
            <div class="flex">
                <Switch
                    id="background-tasks"
                    bind:checked={globalConfig.enable_background_tasks}
                    onCheckedChange={(checked) =>
                        globalConfig.debounceSaveConfig(
                            "enable_background_tasks",
                            String(checked),
                        )}
                />
                <Label for="background-tasks" class="flex flex-col">
                    <span>Background Tasks</span>
                    <span class="font-normal text-muted-foreground"
                        >Automatically capture active window and user intention.</span
                    >
                </Label>
            </div>
            <div class="flex flex-col md:flex-row gap-x-8 gap-y-4">
                <div class="flex gap-x-2">
                    <div class="flex flex-col w-20 items-center">
                        <Slider
                            type="single"
                            bind:value={globalConfig.screenshot_delay}
                            min={10}
                            max={20}
                            step={1}
                            onValueChange={(value) =>
                                globalConfig.debounceSaveConfig(
                                    "screenshot_delay",
                                    String(value),
                                )}
                        />
                        {globalConfig.screenshot_delay} sec
                    </div>
                    <Label for="screenshot-delay" class="flex flex-col">
                        <span>Screenshot Delay</span>
                        <span class="text-xs text-gray-500"
                            >Delay to capture active window</span
                        >
                    </Label>
                </div>
                <div class="flex gap-x-2">
                    <div class="flex flex-col w-20 items-center">
                        <Slider
                            type="single"
                            bind:value={globalConfig.user_intention_delay}
                            min={5}
                            max={30}
                            step={1}
                            onValueChange={(value) =>
                                globalConfig.debounceSaveConfig(
                                    "user_intention_delay",
                                    String(value),
                                )}
                        />
                        {globalConfig.user_intention_delay} min
                    </div>
                    <Label for="user-intention-delay" class="flex flex-col">
                        <span>User Intention Delay</span>
                        <span class="text-xs text-gray-500"
                            >Delay to process user intention</span
                        >
                    </Label>
                </div>
            </div>
        </div>
    </Card.Content>

    <Card.Content>
        <div class="flex flex-col gap-y-">
            <div class="space-y-2">
                <Label>AI Services Status</Label>

                <!-- Zero Shot Classifier Status -->
                <!-- <div>
                    <div class="flex justify-between items-center">
                        <span class="text-sm font-medium"
                            >Zero Shot Classifier</span
                        >
                        {#if zeroShotReady}
                            <div class="flex items-center gap-2">
                                <div
                                    class="h-2 w-2 bg-green-500 rounded-full"
                                ></div>
                                <span class="text-sm text-green-600">Ready</span
                                >
                            </div>
                        {:else}
                            <div class="flex items-center gap-2">
                                <div
                                    class="h-2 w-2 bg-yellow-500 rounded-full animate-pulse"
                                ></div>
                                <span class="text-sm text-yellow-600"
                                    >Loading...</span
                                >
                            </div>
                        {/if}
                    </div>
                    {#if zeroShotReady}
                        <span class="text-xs text-muted-foreground">
                            {zeroShotClassifier.getCurrentModel()}
                        </span>
                    {:else}
                        <div class="mt-2">
                            <Progress
                                value={zeroShotProgress}
                                class="w-full h-2"
                            />
                        </div>
                    {/if}
                </div> -->

                <!-- Feature Extractor Status -->
                <div>
                    <div class="flex justify-between items-center">
                        <span class="text-sm font-medium"
                            >Feature Extractor</span
                        >
                        {#if featureExtractorInfo.is_ready}
                            <div class="flex items-center gap-2">
                                <div
                                    class="h-2 w-2 bg-green-500 rounded-full"
                                ></div>
                                <span class="text-sm text-green-600">Ready</span
                                >
                            </div>
                        {:else}
                            <div class="flex items-center gap-2">
                                <div
                                    class="h-2 w-2 bg-yellow-500 rounded-full animate-pulse"
                                ></div>
                                <span class="text-sm text-yellow-600"
                                    >Loading...</span
                                >
                            </div>
                        {/if}
                    </div>
                    {#if featureExtractorInfo.is_ready}
                        <span class="text-xs text-muted-foreground">
                            {featureExtractorInfo?.model_id || "Unknown"}
                        </span>
                    {:else}
                        <div class="mt-2">
                            <Progress
                                value={featureExtractorProgress}
                                class="w-full h-2"
                            />
                        </div>
                    {/if}
                </div>
            </div>
        </div></Card.Content
    >
</Card.Root>
