<script lang="ts">
    import { Button } from "$lib/components/ui/button";
    import * as Card from "$lib/components/ui/card";

    import { AppWindow, Brain, Camera, LoaderCircleIcon } from "lucide-svelte";
    import ResultDisplay from "./ResultDisplay.svelte";
    import type { Screenshot, UserIntentionHistory } from "$lib/types";
    import { analyzeUserIntention } from "$lib/utils/analyzeUserIntention";
    import { takeScreenshot } from "$lib/utils/takeScreenshot";
    import { getScreenshotsContext } from "$lib/utils/screenshotsContext";

    let { error = $bindable() } = $props<{
        error?: string;
    }>();

    let currentAction = $state<"screenshot" | "analyze" | "screenshot_context">(
        "screenshot",
    );
    let screenshot = $state<Screenshot | null>(null);
    let userIntention = $state<UserIntentionHistory | null>(null);
    let isAnalyzing = $state(false);
    let screenshotContext = $state<string>("");

    async function handleAnalyzeUserIntention() {
        isAnalyzing = true;
        screenshotContext = "";
        screenshot = null;
        userIntention = null;
        error = "";

        try {
            const result = await analyzeUserIntention(15);
            userIntention = result;
        } catch (err) {
            console.error("Failed to analyze user intention:", err);
            error = err instanceof Error ? err.message : String(err);
        } finally {
            isAnalyzing = false;
        }
    }

    async function handleTakeScreenshot(mode: "window" | "fullscreen") {
        isAnalyzing = true;
        screenshotContext = "";
        screenshot = null;
        userIntention = null;
        error = "";
        const resp = await takeScreenshot(mode);
        screenshot = resp.screenshot;
        error = resp.error;
        isAnalyzing = false;
    }

    async function handleGetScreenshotContext() {
        isAnalyzing = true;
        screenshotContext = "";
        screenshot = null;
        userIntention = null;
        error = "";
        const resp = await getScreenshotsContext();
        if (!resp) {
            error = "No screenshot context available";
        } else {
            screenshotContext = resp;
        }
        isAnalyzing = false;
    }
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
    <Card.Content class="flex items-center  flex-col space-y-4">
        <div class="grid grid-cols-2 gap-4">
            <Button
                variant="outline"
                class="w-full"
                disabled={isAnalyzing}
                onclick={() => {
                    handleTakeScreenshot("window");
                    currentAction = "screenshot";
                }}
            >
                <Camera class="mr-2 h-4 w-4" />
                Get Active Window
            </Button>
            <Button
                variant="outline"
                class="w-full"
                disabled={isAnalyzing}
                onclick={() => {
                    handleAnalyzeUserIntention();
                    currentAction = "analyze";
                }}
            >
                <Brain class="mr-2 h-4 w-4" />
                Analyze User Intention
            </Button>
        </div>
        <Button
            variant="outline"
            class="w-64"
            disabled={isAnalyzing}
            onclick={() => {
                handleGetScreenshotContext();
                currentAction = "screenshot_context";
            }}
        >
            <AppWindow class="mr-2 h-4 w-4" />
            Get Screenshots Context
        </Button>
        <ResultDisplay
            {screenshot}
            {userIntention}
            {screenshotContext}
            {error}
        />
    </Card.Content>
</Card.Root>
