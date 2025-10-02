<script lang="ts">
    import { Label } from "$lib/components/ui/label";
    import { Input } from "$lib/components/ui/input";
    import * as Card from "$lib/components/ui/card";
    import { Slider } from "$lib/components/ui/slider";
    import { Switch } from "$lib/components/ui/switch";
    import { Progress } from "$lib/components/ui/progress";
    import { globalConfig } from "$lib/stores/globalConfig.svelte";
    import { onMount } from "svelte";
    import { listen } from "@tauri-apps/api/event";
    import type { EmbeddingServiceInfo } from "$lib/types";
    import { invoke } from "@tauri-apps/api/core";
    import { TriangleAlert } from "lucide-svelte";
    import Button from "./ui/button/button.svelte";

    let featureExtractorProgress = $state(0);
    let featureExtractorInfo = $state<EmbeddingServiceInfo>({
        model_id: "Unknown",
        revision: "Unknown",
        is_ready: false,
        device: "CPU",
    });

    // Connection validation state
    let isValid = $state(false);
    let connectionError = $state<string>("");

    const providers = {
        OpenRouter: "https://openrouter.ai/api",
        "LM-Studio": "http://127.0.0.1:1234",
        Ollama: "http://127.0.0.1:11434",
        Custom: "",
    };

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

    async function validateConnection() {
        if (!globalConfig.base_url) {
            connectionError = "Please provide API URL";
            return;
        }

        isValid = false;
        connectionError = "";

        try {
            isValid = await invoke<boolean>("validate_connection");
            connectionError = "";
        } catch (error) {
            isValid = false;
            console.error(error);
            connectionError =
                "No valid connection, check your API URL and/or API key";
        }
    }

    // Reset connection status when config changes
    async function onConfigChange() {
        isValid = false;
        connectionError = "";
        globalConfig.enable_background_tasks = false;
        await invoke("set_config_value", {
            key: "enable_background_tasks",
            value: String(false),
        });
    }

    onMount(() => {
        validateConnection();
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
            <Label for="api-key">API Key</Label>
            <Input
                id="api-key"
                type="password"
                placeholder="Enter your API key..."
                bind:value={globalConfig.api_key}
                oninput={(e) => {
                    globalConfig.debounceSaveConfig(
                        "api_key",
                        e.currentTarget.value,
                    );
                    onConfigChange();
                }}
            />
        </div>

        <div class="grid w-full items-center gap-1.5">
            <div class="flex flex-row w-full">
                <Label for="url" class="w-20">API URL</Label>
                <div class="grid w-full items-center gap-1.5">
                    {#if isValid}
                        <div
                            class="flex items-center gap-2 text-sm text-green-600"
                        >
                            <span>Valid Connection</span>
                        </div>
                    {:else}
                        <div
                            class="flex items-center gap-2 text-sm text-red-600"
                        >
                            <span>{connectionError}</span>
                        </div>
                    {/if}
                </div>
            </div>
            <div class="relative">
                <Button
                    class="absolute right-0 top-0 px-3 py-1 "
                    onclick={validateConnection}
                    disabled={isValid ||
                        (!globalConfig.base_url.startsWith("http://") &&
                            !globalConfig.base_url.startsWith("https://"))}
                >
                    Test
                </Button>

                <Input
                    id="url"
                    type="text"
                    placeholder="http://api.example.com"
                    bind:value={globalConfig.base_url}
                    oninput={(e) => {
                        globalConfig.debounceSaveConfig(
                            "base_url",
                            e.currentTarget.value,
                        );
                        onConfigChange();
                    }}
                />
            </div>

            <div class="flex flex-row gap-x-2 px-20 text-xs underline">
                {#each Object.entries(providers) as [key, value]}
                    <div class="grid w-full items-center gap-1.">
                        <button
                            class="cursor-pointer"
                            onclick={() => {
                                globalConfig.base_url = value;
                                globalConfig.debounceSaveConfig(
                                    "base_url",
                                    value,
                                );
                                onConfigChange();
                            }}
                        >
                            {key}
                        </button>
                    </div>
                {/each}
            </div>
        </div>

        <div class="grid w-full items-center gap-1.5">
            <div class="flex items-center space-x-2 mb-3">
                <Switch
                    id="use-same-model"
                    bind:checked={globalConfig.use_same_model}
                    onCheckedChange={(checked) =>
                        globalConfig.debounceSaveConfig(
                            "use_same_model",
                            String(checked),
                        )}
                />
                <Label for="use-same-model"
                    >Use the same model for everything</Label
                >
            </div>
        </div>

        {#if globalConfig.use_same_model}
            <div class="grid w-full items-center gap-1.5">
                <Label for="model">Model</Label>
                <p
                    class="flex items-center gap-1 text-sm text-muted-foreground"
                >
                    <TriangleAlert class="size-4" />
                    Must have vision support
                </p>
                <Input
                    id="model"
                    type="text"
                    placeholder="e.g., qwen/qwen2.5-vl-7b"
                    bind:value={globalConfig.vision_model}
                    oninput={(e) =>
                        globalConfig.debounceSaveConfig(
                            "vision_model",
                            e.currentTarget.value,
                        )}
                />
            </div>
        {:else}
            <div class="space-y-4">
                <div class="grid w-full items-center gap-1.5">
                    <Label for="vision_model">Vision Model</Label>
                    <p class="text-sm text-muted-foreground">
                        For Screenshot and User Intention Analysis
                    </p>
                    <Input
                        id="model"
                        type="text"
                        placeholder="e.g., qwen/qwen2.5-vl-7b"
                        bind:value={globalConfig.vision_model}
                        oninput={(e) =>
                            globalConfig.debounceSaveConfig(
                                "vision_model",
                                e.currentTarget.value,
                            )}
                    />
                </div>

                <div class="grid w-full items-center gap-1.5">
                    <Label for="chat_model">Chat Model</Label>
                    <p class="text-sm text-muted-foreground">
                        For Suggestions and Chat
                    </p>
                    <Input
                        id="chat_model"
                        type="text"
                        placeholder="e.g., qwen/qwen3-4b-thinking-2507"
                        bind:value={globalConfig.chat_model}
                        oninput={(e) =>
                            globalConfig.debounceSaveConfig(
                                "chat_model",
                                e.currentTarget.value,
                            )}
                    />
                </div>
            </div>
        {/if}

        <div class="border-b border-gray-300 my-4"></div>

        <Card.Root class="pt-0">
            <div
                class="w-full flex flex-col items-center justify-between p-4 bg-white gap-y-4"
            >
                <div class="w-full flex flex-row items-center justify-between">
                    <div class="space-y-1">
                        <h4 class="text-base font-medium">Enable Assistant</h4>
                        <span
                            class="flex items-center gap-x-1 text-sm text-muted-foreground"
                        >
                            {#if !isValid}
                                <TriangleAlert class="size-5 text-amber-600" />
                                Please validate API connection first to enable assistant.
                            {:else}
                                Automatically capture active window and user
                                intention, and provide suggestions.
                            {/if}
                        </span>
                    </div>
                    <Switch
                        id="background-tasks"
                        bind:checked={globalConfig.enable_background_tasks}
                        disabled={!isValid}
                        onCheckedChange={(checked) =>
                            globalConfig.debounceSaveConfig(
                                "enable_background_tasks",
                                String(checked),
                            )}
                    />
                </div>
                <div
                    class="w-full flex items-center justify-between px-4 py-2 rounded-lg border bg-white"
                >
                    <div class="space-y-0.5">
                        <h4 class="text-sm font-medium">
                            Screenshot Capture Delay
                        </h4>
                        <p class="text-sm text-muted-foreground">
                            Delay to capture active window
                        </p>
                    </div>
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
                </div>
                <div
                    class="w-full flex items-center justify-between px-4 py-2 rounded-lg border bg-white"
                >
                    <div class="space-y-0.5">
                        <h4 class="text-sm font-medium">
                            User intention delay
                        </h4>
                        <p class="text-sm text-muted-foreground">
                            Delay to process user intention
                        </p>
                    </div>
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
                </div>
            </div>
        </Card.Root>
    </Card.Content>

    <div class="border-b border-gray-300 my-4"></div>

    <Card.Content>
        <div class="flex flex-col gap-y-">
            <div class="space-y-2">
                <Label>AI Services Status</Label>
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
