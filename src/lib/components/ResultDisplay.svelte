<script lang="ts">
    import type { Screenshot } from "$lib/types";
    import * as Card from "$lib/components/ui/card";
    import * as Alert from "$lib/components/ui/alert";
    import { Terminal } from "lucide-svelte";
    import { onMount } from "svelte";
    import { listen } from "@tauri-apps/api/event";

    let { error, screenshot } = $props<{
        error: string;
        screenshot: Screenshot;
    }>();

    let llmDescription = $state("");
    let llmUserIntention = $state("");
    let llmError = $state("");

    onMount(async () => {
        const unlistenLLMResponse = await listen<{
            description: string;
            user_intention: string;
            error: string;
        }>("llm-response", async (event) => {
            const { description, user_intention, error } = event.payload;
            llmDescription = description;
            llmUserIntention = user_intention;
            llmError = error || "";
        });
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

        {#if llmError}
            <Alert.Root variant="destructive">
                <Terminal class="h-4 w-4" />
                <Alert.Title>LLM Error</Alert.Title>
                <Alert.Description>{llmError}</Alert.Description>
            </Alert.Root>
        {:else}
            {#if llmDescription}
                <div class="space-y-2">
                    <div class="font-semibold text-sm">Description:</div>
                    <div
                        class="text-sm text-muted-foreground p-3 bg-muted rounded-md"
                    >
                        {llmDescription}
                    </div>
                </div>
            {/if}

            {#if llmUserIntention}
                <div class="space-y-2">
                    <div class="font-semibold text-sm">User Intention:</div>
                    <div
                        class="text-sm text-muted-foreground p-3 bg-muted rounded-md"
                    >
                        {llmUserIntention}
                    </div>
                </div>
            {/if}
        {/if}
    </Card.Content>
</Card.Root>
