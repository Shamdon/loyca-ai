<script lang="ts">
    import type { GlobalConfig } from "$lib/types";
    import { Input } from "$lib/components/ui/input";
    import { Label } from "$lib/components/ui/label";
    import * as Card from "$lib/components/ui/card";
    import * as Select from "$lib/components/ui/select";

    let {
        globalConfig = $bindable(),
        debouncedSetConfig,
        customPrompt = $bindable(),
    } = $props<{
        globalConfig: GlobalConfig;
        debouncedSetConfig: (key: string, value: string) => void;
        customPrompt: string;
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
            <p class="text-sm text-muted-foreground">
                Get models from <a
                    href="https://openrouter.ai/models"
                    target="_blank"
                    class="font-medium text-primary underline-offset-4 hover:underline"
                    >OpenRouter.ai</a
                >
            </p>
        </div>

        <div class="grid w-full items-center gap-1.5">
            <Label for="prompt">Custom Prompt (optional)</Label>
            <Input
                id="prompt"
                type="text"
                placeholder="e.g., What is in this image?"
                bind:value={customPrompt}
            />
        </div>
    </Card.Content>
</Card.Root>
