<script lang="ts">
    import type { GlobalConfig } from "$lib/types";
    import { Label } from "$lib/components/ui/label";
    import { Input } from "$lib/components/ui/input";
    import * as Card from "$lib/components/ui/card";
    import * as Select from "$lib/components/ui/select";
    import { Slider } from "$lib/components/ui/slider";
    import { Switch } from "$lib/components/ui/switch";

    let { globalConfig = $bindable<GlobalConfig>(), debouncedSetConfig } =
        $props<{
            globalConfig: GlobalConfig;
            debouncedSetConfig: (key: string, value: string) => void;
        }>();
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
                    if (v) debouncedSetConfig("provider", v);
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
                    debouncedSetConfig("api_key", e.currentTarget.value)}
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
                        debouncedSetConfig("base_url", e.currentTarget.value)}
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
                    debouncedSetConfig("model", e.currentTarget.value)}
            />
        </div>

        <div
            class="flex flex-row items-center justify-center space-x-2 rounded-lg border p-4"
        >
            <div class="flex">
                <Switch
                    id="auto-screenshot"
                    bind:checked={globalConfig.auto_screenshot}
                    onCheckedChange={(checked) =>
                        debouncedSetConfig("auto_screenshot", String(checked))}
                />
                <Label for="auto-screenshot" class="flex flex-col">
                    <span>Auto-Screenshot</span>
                    <span class="font-normal text-muted-foreground"
                        >Automatically capture active window.</span
                    >
                </Label>
            </div>
            <div class="flex gap-x-2">
                <div class="flex flex-col w-20 items-center">
                    <Slider
                        type="single"
                        bind:value={globalConfig.screenshot_delay}
                        min={1}
                        max={20}
                        step={1}
                        onValueChange={(value) =>
                            debouncedSetConfig(
                                "screenshot_delay",
                                String(value),
                            )}
                    />
                    {globalConfig.screenshot_delay}
                </div>
                <Label for="screenshot-delay" class="flex flex-col">
                    <span>Screenshot Delay</span>
                </Label>
            </div>
        </div>
    </Card.Content>
</Card.Root>
