<script lang="ts">
    import type { WindowInfo } from "$lib/types";
    import { invoke } from "@tauri-apps/api/core";
    import { onMount } from "svelte";
    import ConfigForm from "$lib/components/ConfigForm.svelte";
    import ActionPanel from "$lib/components/ActionPanel.svelte";
    import ResultDisplay from "$lib/components/ResultDisplay.svelte";
    import { zeroShotClassifier } from "$lib/services/zeroShotClassification";
    import { featureExtractor } from "$lib/services/featureExtraction";
    import { takeScreenshot } from "$lib/utils/takeScreenshot";
    import Button from "$lib/components/ui/button/button.svelte";
    import CloseAppModal from "$lib/components/CloseAppModal.svelte";
    import { X } from "lucide-svelte";

    let selectedImagePath = $state("");
    let selectedImagePreview = $state("");
    let error = $state("");
    let lastWindowInfo = $state<WindowInfo | null>(null);

    let activeSection = $state("configuration");
    let showCloseModal = $state(false);

    function openCloseModal() {
        showCloseModal = true;
    }

    // Lifecycle and Listeners
    onMount(async () => {
        try {
            await invoke("create_avatar_window");
        } catch (error) {
            console.error("Failed to create avatar window:", error);
        }

        await Promise.all([
            zeroShotClassifier.initWorker(),
            featureExtractor.initWorker(),
        ]);

        const results = await zeroShotClassifier.classify(
            ["horrible experience"],
            ["positive", "negative"],
        );
        console.log("RESULT", results);

        const feature = await featureExtractor.extractSingleFeature(
            "horrible experience",
        );
        console.log("FEATURES", feature);
    });
</script>

<main class="flex h-screen">
    <!-- Left Sidebar -->
    <div class="w-64 bg-gray-100 border-r border-gray-200 flex flex-col">
        <div class="p-4 border-b border-gray-200">
            <div class="flex items-center justify-between mb-2">
                <h1 class="text-2xl font-bold text-primary">Loyca.ai</h1>
                <Button
                    variant="outline"
                    onclick={openCloseModal}
                    class="hover:bg-red-500"
                >
                    <X class="w-4 h-4" />
                    Close App
                </Button>
            </div>
            <p class="text-sm text-muted-foreground">Your AI companion</p>
        </div>

        <nav class="flex-1 p-4">
            <ul class="space-y-2">
                <li>
                    <Button
                        variant="sidebar"
                        class={activeSection === "configuration"
                            ? "bg-gray-200 font-bold"
                            : ""}
                        onclick={() => (activeSection = "configuration")}
                    >
                        Configuration
                    </Button>
                </li>
                <li>
                    <Button
                        variant="sidebar"
                        class={activeSection === "testing"
                            ? "bg-gray-200 font-bold"
                            : ""}
                        onclick={() => (activeSection = "testing")}
                    >
                        Testing
                    </Button>
                </li>
            </ul>
        </nav>
    </div>

    <!-- Main Content Area -->
    <div class="flex-1 flex flex-col overflow-hidden">
        <div class="flex-1 overflow-y-auto p-8">
            {#if activeSection === "configuration"}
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
                                onTakeScreenshot={(mode) => {
                                    takeScreenshot(mode).then((screenshot) => {
                                        selectedImagePath =
                                            screenshot.selectedImagePath;
                                        selectedImagePreview =
                                            screenshot.selectedImagePreview;
                                        lastWindowInfo =
                                            screenshot.lastWindowInfo;
                                        error = screenshot.error;
                                    });
                                }}
                            />
                        </div>

                        <div class="lg:sticky lg:top-8">
                            <ResultDisplay
                                {error}
                                {selectedImagePreview}
                                {selectedImagePath}
                                {lastWindowInfo}
                            />
                        </div>
                    </div>
                </div>
            {/if}
        </div>
    </div>
</main>

<CloseAppModal
    bind:open={showCloseModal}
    onOpenChange={(open) => (showCloseModal = open)}
/>
