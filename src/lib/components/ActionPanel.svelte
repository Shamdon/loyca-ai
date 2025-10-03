<script lang="ts">
    import { Button } from "$lib/components/ui/button";
    import * as Card from "$lib/components/ui/card";

    import { AppWindow, Brain, LoaderCircleIcon } from "lucide-svelte";
    import ResultDisplay from "./ResultDisplay.svelte";
    import type { Screenshot, UserIntentionHistory } from "$lib/types";

    let {
        onTakeScreenshot,
        onAnalyzeUserIntention,
        isAnalyzing = false,
        screenshot,
        userIntention,
        error,
    } = $props<{
        onTakeScreenshot: (mode: "fullscreen" | "window") => void;
        onAnalyzeUserIntention: () => void;
        isAnalyzing?: boolean;
        screenshot: Screenshot | null;
        userIntention: UserIntentionHistory | null;
        error?: string;
    }>();

    let currentAction = $state<"screenshot" | "analyze">("screenshot");
</script>

<Card.Root>
    <Card.Header>
        <Card.Title>Actions</Card.Title>
        <Card.Description>
            {#if isAnalyzing}
                <div
                    class="flex items-center text-sm text-muted-foreground pt-2"
                >
                    <LoaderCircleIcon class="mr-2 h-4 w-4 animate-spin" />
                    Processing {currentAction}...
                </div>
            {:else}
                Choose an action to perform
            {/if}
        </Card.Description>
    </Card.Header>
    <Card.Content class="space-y-4">
        <div class="grid grid-cols-2 gap-4">
            <Button
                variant="outline"
                class="w-full"
                disabled={isAnalyzing}
                onclick={() => {
                    onTakeScreenshot("window");
                    currentAction = "screenshot";
                }}
            >
                <AppWindow class="mr-2 h-4 w-4" />
                Active Window
            </Button>
            <Button
                variant="outline"
                class="w-full"
                disabled={isAnalyzing}
                onclick={() => {
                    onAnalyzeUserIntention();
                    currentAction = "analyze";
                }}
            >
                <Brain class="mr-2 h-4 w-4" />
                Analyze User Intention
            </Button>
        </div>
        <ResultDisplay {screenshot} {userIntention} {error} />
    </Card.Content>
</Card.Root>
