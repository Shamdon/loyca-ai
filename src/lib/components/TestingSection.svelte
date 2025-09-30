<script lang="ts">
    import type { Screenshot, UserIntentionHistory } from "$lib/types";
    import { getAllWindows, Window } from "@tauri-apps/api/window";
    import { takeScreenshot } from "$lib/utils/takeScreenshot";
    import { analyzeUserIntention } from "$lib/utils/analyzeUserIntention";
    import Button from "$lib/components/ui/button/button.svelte";
    import ActionPanel from "$lib/components/ActionPanel.svelte";
    import ResultDisplay from "$lib/components/ResultDisplay.svelte";
    import { onMount } from "svelte";

    let screenshot = $state<Screenshot | null>(null);
    let userIntention = $state<UserIntentionHistory | null>(null);
    let isAnalyzing = $state(false);
    let error = $state<string>("");
    let avatarWindow: Window | null = $state(null);
    let avatarWindowDecorations = $state(false);

    function toggleAvatarWindowDecorations() {
        avatarWindowDecorations = !avatarWindowDecorations;
        if (avatarWindow) {
            avatarWindow.setDecorations(avatarWindowDecorations);
        }
    }

    async function handleAnalyzeUserIntention() {
        isAnalyzing = true;
        userIntention = null;
        screenshot = null;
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
        screenshot = null;
        userIntention = null;
        error = "";
        const resp = await takeScreenshot(mode);
        screenshot = resp.screenshot;
        error = resp.error;
        isAnalyzing = false;
    }

    onMount(async () => {
        const windows = await getAllWindows();
        avatarWindow =
            windows.find((window) => window.label === "avatar") ?? null;
        avatarWindowDecorations = (await avatarWindow?.isDecorated()) ?? false;
    });
</script>

<div class="max-w-4xl mx-auto space-y-8">
    <div>
        <Button
            variant="outline"
            onclick={toggleAvatarWindowDecorations}
            class="absolute right-8 top-8"
        >
            {avatarWindowDecorations ? "Remove" : "Add"} Avatar Decorations
        </Button>
        <h2 class="text-3xl font-bold tracking-tight mb-2">Testing</h2>
        <p class="text-muted-foreground mb-6">
            Test your AI configuration and analyze screenshots
        </p>
    </div>

    <div class="grid grid-cols-1 gap-8 lg:grid-cols-2 lg:items-start">
        <div class="space-y-6">
            <ActionPanel
                onTakeScreenshot={(mode) => handleTakeScreenshot(mode)}
                onAnalyzeUserIntention={handleAnalyzeUserIntention}
                {isAnalyzing}
            />
        </div>

        <div class="lg:sticky lg:top-8">
            <ResultDisplay {screenshot} {userIntention} {error} />
        </div>
        <img
            src="/loyca/surprised_big.png"
            alt="logo"
            class="fixed -right-2 -bottom-32 pointer-events-none w-64 opacity-20 overflow-hidden"
        />
    </div>
</div>
