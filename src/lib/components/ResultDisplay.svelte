<script lang="ts">
    import type { WindowInfo } from "$lib/types";
    import * as Card from "$lib/components/ui/card";
    import * as Alert from "$lib/components/ui/alert";
    import { Terminal } from "lucide-svelte";

    let {
        error,
        analysisResult,
        selectedImagePreview,
        selectedImagePath,
        lastWindowInfo,
    } = $props<{
        error: string;
        analysisResult: string;
        selectedImagePreview: string;
        selectedImagePath: string;
        lastWindowInfo: WindowInfo | null;
    }>();
</script>

<Card.Root class="min-h-[300px]">
    <Card.Header>
        <Card.Title>Result</Card.Title>
        <Card.Description
            >The captured image and AI analysis will appear here.</Card.Description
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

        {#if selectedImagePreview}
            <div class="space-y-2">
                <img
                    src={selectedImagePreview}
                    alt="Screenshot preview"
                    class="max-h-64 w-full rounded-md border object-contain"
                />
                <div class="text-center text-sm text-muted-foreground">
                    <p>{selectedImagePath}</p>
                    {#if lastWindowInfo}
                        <p>
                            {lastWindowInfo.title} - {lastWindowInfo.process_name}
                        </p>
                    {/if}
                </div>
            </div>
        {/if}

        {#if analysisResult}
            <div>
                <h3 class="mb-2 font-semibold">AI Analysis Result:</h3>
                <div
                    class="prose prose-sm dark:prose-invert max-w-none whitespace-pre-wrap rounded-md border bg-muted p-4"
                >
                    {analysisResult}
                </div>
            </div>
        {/if}

        {#if !selectedImagePreview && !analysisResult && !error}
            <div
                class="flex h-48 items-center justify-center rounded-lg border-2 border-dashed text-muted-foreground"
            >
                <p>Your results will be displayed here</p>
            </div>
        {/if}
    </Card.Content>
</Card.Root>
