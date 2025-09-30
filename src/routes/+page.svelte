<script lang="ts">
    import type { Screenshot, UserIntentionHistory } from "$lib/types";
    import { invoke } from "@tauri-apps/api/core";
    import { onMount } from "svelte";
    import ConfigForm from "$lib/components/ConfigForm.svelte";
    import ActionPanel from "$lib/components/ActionPanel.svelte";
    import ResultDisplay from "$lib/components/ResultDisplay.svelte";
    import BanditStatsPanel from "$lib/components/BanditStatsPanel.svelte";
    import { takeScreenshot } from "$lib/utils/takeScreenshot";
    import { analyzeUserIntention } from "$lib/utils/analyzeUserIntention";
    import Button from "$lib/components/ui/button/button.svelte";
    import CloseAppModal from "$lib/components/CloseAppModal.svelte";
    import WindowInfoPanel from "$lib/components/WindowInfoPanel.svelte";
    import McpManagement from "$lib/components/McpManagement.svelte";
    import {
        X,
        Server,
        Settings,
        TestTube,
        TrendingUp,
        AppWindowIcon,
    } from "lucide-svelte";

    let screenshot = $state<Screenshot | null>(null);
    let error = $state<string>("");
    let activeSection = $state("configuration");
    let showCloseModal = $state(false);

    let userIntention = $state<UserIntentionHistory | null>(null);
    let isAnalyzing = $state(false);

    function openCloseModal() {
        showCloseModal = true;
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

    // Lifecycle and Listeners
    onMount(async () => {
        try {
            await invoke("create_avatar_window");
        } catch (error) {
            console.error("Failed to create avatar window:", error);
        }
    });
</script>

<main class="flex h-screen">
    <!-- Left Sidebar -->
    <div class="w-48 bg-gray-100 border-r border-gray-200 flex flex-col">
        <div class="p-4 border-b border-gray-200">
            <div class="relative flex items-center justify-between">
                <h1 class="text-2xl font-bold text-primary">Loyca.ai</h1>
                <img
                    src="/loyca/logo.png"
                    alt="logo"
                    class="absolute -right-2 -top-2 pointer-events-none z-2 w-16"
                />
            </div>
            <p class="text-sm text-muted-foreground">AI companion</p>
        </div>

        <nav class="relative flex-1 p-4">
            <ul class="space-y-2">
                <li class="w-40 absolute bottom-4 left-4 overflow-auto">
                    <div class="border-b border-gray-300 w-full mb-4"></div>

                    <Button
                        variant="sidebar"
                        class={activeSection === "testing"
                            ? "bg-gray-200 font-bold"
                            : ""}
                        onclick={() => (activeSection = "testing")}
                    >
                        <TestTube class="w-4 h-4 mr-2" />

                        Testing
                    </Button>
                </li>
                <li>
                    <Button
                        variant="sidebar"
                        class={activeSection === "configuration"
                            ? "bg-gray-200 font-bold"
                            : ""}
                        onclick={() => (activeSection = "configuration")}
                    >
                        <Settings class="w-4 h-4 mr-2" />
                        Configuration
                    </Button>
                </li>
                <div class="border-b border-gray-300"></div>
                <li>
                    <Button
                        variant="sidebar"
                        class={activeSection === "window-info"
                            ? "bg-gray-200 font-bold"
                            : ""}
                        onclick={() => (activeSection = "window-info")}
                    >
                        <AppWindowIcon class="w-4 h-4 mr-2" />
                        Window Info
                    </Button>
                </li>
                <li>
                    <Button
                        variant="sidebar"
                        class={activeSection === "bandit"
                            ? "bg-gray-200 font-bold"
                            : ""}
                        onclick={() => (activeSection = "bandit")}
                    >
                        <TrendingUp class="w-4 h-4 mr-2" />
                        Bandit Stats
                    </Button>
                </li>
                <li>
                    <Button
                        variant="sidebar"
                        class={activeSection === "mcp"
                            ? "bg-gray-200 font-bold"
                            : ""}
                        onclick={() => (activeSection = "mcp")}
                    >
                        <Server class="w-4 h-4 mr-2" />
                        MCP Servers
                    </Button>
                </li>
            </ul>
        </nav>
    </div>

    <!-- Main Content Area -->
    <div class="flex-1 flex flex-col overflow-hidden">
        <div class="flex-1 overflow-y-auto p-8">
            {#if activeSection === "configuration"}
                <Button
                    variant="outline"
                    onclick={openCloseModal}
                    class="hover:bg-red-500 absolute right-8 top-8"
                >
                    <X class="w-4 h-4" />
                    Close App
                </Button>
                <div class="max-w-4xl mx-auto space-y-8">
                    <div>
                        <h2 class="text-3xl font-bold tracking-tight mb-2">
                            Configuration
                        </h2>
                        <p class="text-muted-foreground mb-6">
                            Configure your AI settings and preferences
                        </p>
                    </div>

                    <div class="space-y-6">
                        <ConfigForm />
                    </div>
                </div>
            {:else if activeSection === "testing"}
                <div class="max-w-4xl mx-auto space-y-8">
                    <div>
                        <h2 class="text-3xl font-bold tracking-tight mb-2">
                            Testing
                        </h2>
                        <p class="text-muted-foreground mb-6">
                            Test your AI configuration and analyze screenshots
                        </p>
                    </div>

                    <div
                        class="grid grid-cols-1 gap-8 lg:grid-cols-2 lg:items-start"
                    >
                        <div class="space-y-6">
                            <ActionPanel
                                onTakeScreenshot={(mode) =>
                                    handleTakeScreenshot(mode)}
                                onAnalyzeUserIntention={handleAnalyzeUserIntention}
                                {isAnalyzing}
                            />
                        </div>

                        <div class="lg:sticky lg:top-8">
                            <ResultDisplay
                                {screenshot}
                                {userIntention}
                                {error}
                            />
                        </div>
                        <img
                            src="/loyca/surprised_big.png"
                            alt="logo"
                            class="absolute -right-2 bottom-2 pointer-events-none w-64 opacity-20"
                        />
                    </div>
                </div>
            {:else if activeSection === "window-info"}
                <div class="max-w-6xl mx-auto space-y-8">
                    <WindowInfoPanel />
                </div>
            {:else if activeSection === "bandit"}
                <div class="max-w-6xl mx-auto space-y-8">
                    <BanditStatsPanel />
                </div>
            {:else if activeSection === "mcp"}
                <div class="max-w-6xl mx-auto space-y-8">
                    <McpManagement />
                </div>
            {/if}
        </div>
    </div>
</main>

<CloseAppModal
    bind:open={showCloseModal}
    onOpenChange={(open) => (showCloseModal = open)}
/>
