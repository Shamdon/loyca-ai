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
    import Label from "./ui/label/label.svelte";
    import Input from "./ui/input/input.svelte";

    let screenshot = $state<Screenshot | null>(null);
    let userIntention = $state<UserIntentionHistory | null>(null);
    let isAnalyzing = $state(false);
    let error = $state<string>("");
    let avatarWindow: Window | null = $state(null);
    let avatarWindowDecorations = $state(false);
    let showRestartDialog = $state(false);
    let isRestarting = $state(false);
    let userStateInput = $state("");
    let userIntentionInput = $state("");
    let appDescriptionInput = $state("");
    let isGeneratingFakeSuggestion = $state(false);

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

    async function handleGenerateFakeSuggestion() {
        if (!userStateInput.trim() || !userIntentionInput.trim()) {
            error = "Both userState and userIntention are required";
            return;
        }

        isGeneratingFakeSuggestion = true;
        error = "";

        try {
            const result = await invoke("generate_fake_suggestion", {
                userState: userStateInput,
                userIntention: userIntentionInput,
                appDescription: appDescriptionInput,
            });
        } catch (err) {
            console.error("Failed to generate fake suggestion:", err);
            error = err instanceof Error ? err.message : String(err);
        } finally {
            isGeneratingFakeSuggestion = false;
        }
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
                {screenshot}
                {userIntention}
                {error}
            />
        </div>

        <div class="lg:sticky lg:top-8">
            <!-- Generate Fake Suggestion -->
            <div class="p-4 rounded-lg border bg-white space-y-4">
                <div class="space-y-1">
                    <h4 class="text-sm font-medium">
                        Generate Fake Suggestion
                    </h4>
                    <p class="text-sm text-muted-foreground">
                        Test the suggestion generator with custom state and user
                        intention
                    </p>
                </div>
                <div class="space-y-3">
                    <div class="space-y-2">
                        <Label for="user-state">User State</Label>
                        <Input
                            id="user-state"
                            bind:value={userStateInput}
                            placeholder="e.g., focused"
                        />
                    </div>

                    <div class="space-y-2">
                        <Label for="user-intention">User Intent</Label>
                        <Input
                            id="user-intention"
                            bind:value={userIntentionInput}
                            placeholder="e.g., Creating a web page"
                        />
                    </div>

                    <div class="space-y-2">
                        <Label for="user-screenshot"
                            >Screenshot description</Label
                        >
                        <Input
                            id="user-screenshot"
                            bind:value={appDescriptionInput}
                            placeholder="e.g., A screenshot of a web page"
                        />
                    </div>
                    <Button
                        onclick={handleGenerateFakeSuggestion}
                        disabled={isGeneratingFakeSuggestion ||
                            !userStateInput.trim() ||
                            !userIntentionInput.trim()}
                        class="w-full"
                    >
                        {isGeneratingFakeSuggestion
                            ? "Generating..."
                            : "Generate Fake Suggestion"}
                    </Button>
                </div>
            </div>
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
