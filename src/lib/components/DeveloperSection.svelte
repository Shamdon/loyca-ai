<script lang="ts">
    import type { Screenshot, UserIntentionHistory } from "$lib/types";
    import { getAllWindows, Window } from "@tauri-apps/api/window";
    import { invoke } from "@tauri-apps/api/core";
    import { takeScreenshot } from "$lib/utils/takeScreenshot";
    import { analyzeUserIntention } from "$lib/utils/analyzeUserIntention";
    import Button from "$lib/components/ui/button/button.svelte";
    import Switch from "$lib/components/ui/switch/switch.svelte";
    import ActionPanel from "$lib/components/ActionPanel.svelte";
    import ResultDisplay from "$lib/components/ResultDisplay.svelte";
    import AlertModal from "$lib/components/AlertModal.svelte";
    import { onMount } from "svelte";
    import { RotateCcw } from "lucide-svelte";

    let screenshot = $state<Screenshot | null>(null);
    let userIntention = $state<UserIntentionHistory | null>(null);
    let isAnalyzing = $state(false);
    let error = $state<string>("");
    let avatarWindow: Window | null = $state(null);
    let avatarWindowDecorations = $state(false);
    let showRestartDialog = $state(false);
    let isRestarting = $state(false);

    $effect(() => {
        if (avatarWindow) {
            avatarWindow.setDecorations(avatarWindowDecorations);
        }
    });

    async function handleRestartBandit() {
        isRestarting = true;
        try {
            await invoke("restart_contextual_bandit");
            showRestartDialog = false;
        } catch (err) {
            error = err instanceof Error ? err.message : String(err);
            console.error("Failed to restart bandit:", err);
        } finally {
            isRestarting = false;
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
            class="fixed -right-2 -bottom-32 pointer-events-none w-64 opacity-20 overflow-hidden -z-1"
        />
    </div>

    <!-- Horizontal line separator -->
    <hr class="border-t border-border" />

    <!-- Controls section at the bottom -->
    <div class="space-y-4 z-30">
        <h3 class="text-xl font-semibold">Controls</h3>

        <!-- Avatar decoration switch -->
        <div
            class="flex items-center justify-between p-4 rounded-lg border bg-white"
        >
            <div class="space-y-1">
                <h4 class="text-sm font-medium">Avatar Window Decorations</h4>
                <p class="text-sm text-muted-foreground">
                    Toggle window decorations for the avatar window
                </p>
            </div>
            <Switch bind:checked={avatarWindowDecorations} />
        </div>

        <!-- Restart bandit button -->
        <div
            class="z-30 flex items-center justify-between p-4 rounded-lg border bg-white"
        >
            <div class="space-y-1">
                <h4 class="text-sm font-medium">Contextual Bandit</h4>
                <p class="text-sm text-muted-foreground">
                    Reset the bandit model and clear all statistics
                </p>
            </div>
            <Button
                variant="destructive"
                onclick={() => (showRestartDialog = true)}
                disabled={isRestarting}
            >
                <RotateCcw class="w-4 h-4 mr-2" />
                {isRestarting ? "Restarting..." : "Restart Bandit"}
            </Button>
        </div>

        <!-- Restart bandit confirmation modal -->
        <AlertModal
            bind:open={showRestartDialog}
            title="Restart Contextual Bandit"
            description="This will permanently delete all bandit statistics and the trained model. A new model will be initialized from scratch. This action cannot be undone."
            onConfirm={handleRestartBandit}
            buttonLabel="Restart"
            onOpenChange={(open) => (showRestartDialog = open)}
        />
    </div>
</div>
