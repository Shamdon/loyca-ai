<script lang="ts">
    import type { WindowInfo } from "$lib/types";
    import * as Card from "$lib/components/ui/card";
    import * as Alert from "$lib/components/ui/alert";
    import { Terminal } from "lucide-svelte";

    let { error, selectedImagePreview, selectedImagePath, lastWindowInfo } =
        $props<{
            error: string;
            selectedImagePreview: string;
            selectedImagePath: string;
            lastWindowInfo: WindowInfo | null;
        }>();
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
    </Card.Content>
</Card.Root>
