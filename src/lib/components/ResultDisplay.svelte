<script lang="ts">
    import { type LlmResponse, type Screenshot } from "$lib/types";
    import * as Card from "$lib/components/ui/card";
    import * as Alert from "$lib/components/ui/alert";
    import { Terminal } from "lucide-svelte";
    import { onMount } from "svelte";
    import { listen } from "@tauri-apps/api/event";

    let { error, screenshot } = $props<{
        error: string;
        screenshot: Screenshot;
    }>();

    let llmResponse = $state<LlmResponse>({
        description: "",
        userIntention: "",
        label: "",
        score: 0,
        error: "",
        imagePreview: "",
    });

    onMount(async () => {
        const unlistenLLMResponse = await listen<LlmResponse>(
            "llm-response",
            async (event) => {
                llmResponse = event.payload;
                screenshot.imagePreview = llmResponse.imagePreview;
            },
        );
    });
</script>

<Card.Root class="min-h-[300px]">
    <Card.Header>
        <Card.Title>Result</Card.Title>
        <Card.Description>The captured image will appear here.</Card.Description
        >
    </Card.Header>
    <Card.Content class="space-y-4">
        {#if error}
            <Alert.Root variant="destructive">
                <Terminal class="h-4 w-4" />
                <Alert.Title>Error</Alert.Title>
                <Alert.Description>{error}</Alert.Description>
            </Alert.Root>
        {/if}

        {#if screenshot.imagePreview}
            <div class="space-y-2 relative">
                {#if screenshot.imageId > -1}
                    <div class="absolute top-0 right-2 text-sm text-primary/60">
                        Id #{screenshot.imageId}
                    </div>
                {/if}
                <img
                    src={screenshot.imagePreview}
                    alt="Screenshot preview"
                    class="max-h-64 w-full rounded-md border object-contain"
                />
                <div class="text-center text-sm text-muted-foreground">
                    <p>{screenshot.imagePath}</p>
                    {#if screenshot.windowInfo}
                        <p>
                            {screenshot.windowInfo.title} - {screenshot
                                .windowInfo.process_name}
                        </p>
                    {/if}
                </div>
            </div>
        {/if}

        {#if llmResponse.error}
            <Alert.Root variant="destructive">
                <Terminal class="h-4 w-4" />
                <Alert.Title>LLM Error</Alert.Title>
                <Alert.Description>{llmResponse.error}</Alert.Description>
            </Alert.Root>
        {:else}
            {#if llmResponse.description}
                <div class="space-y-2">
                    <div class="font-semibold text-sm">Description:</div>
                    <div
                        class="text-sm text-muted-foreground p-3 bg-muted rounded-md"
                    >
                        {llmResponse.description}
                    </div>
                </div>
            {/if}

            {#if llmResponse.userIntention}
                <div class="space-y-2">
                    <div class="font-semibold text-sm">User Intention:</div>
                    <div
                        class="text-sm text-muted-foreground p-3 bg-muted rounded-md"
                    >
                        {llmResponse.userIntention}
                    </div>
                </div>
            {/if}
            {#if llmResponse.label && llmResponse.score}
                <div class="space-y-2">
                    <div class="font-semibold text-sm">Label:</div>
                    <div
                        class="text-sm text-muted-foreground p-3 bg-muted rounded-md"
                    >
                        {llmResponse.label} ({llmResponse.score})
                    </div>
                </div>
            {/if}
        {/if}
    </Card.Content>
</Card.Root>
