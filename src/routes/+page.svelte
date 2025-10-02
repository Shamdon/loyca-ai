<script lang="ts">
    import { invoke } from "@tauri-apps/api/core";
    import { onMount } from "svelte";
    import ConfigForm from "$lib/components/ConfigForm.svelte";
    import BanditStatsPanel from "$lib/components/BanditStatsPanel.svelte";
    import Button from "$lib/components/ui/button/button.svelte";
    import CloseAppModal from "$lib/components/CloseAppModal.svelte";
    import WindowInfoPanel from "$lib/components/WindowInfoPanel.svelte";
    import McpManagement from "$lib/components/McpManagement.svelte";
    import DeveloperSection from "$lib/components/DeveloperSection.svelte";
    import {
        X,
        Server,
        Settings,
        TestTube,
        TrendingUp,
        AppWindowIcon,
    } from "lucide-svelte";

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
    });
</script>

<main class="flex h-screen">
    <!-- Left Sidebar -->
    <div class="w-48 bg-gray-100 border-r border-gray-200 flex flex-col">
        <div class="p-4 border-b border-gray-200">
            <div
                class="relative flex items-center justify-between font-jersey15"
            >
                <h1 class="text-4xl text-primary">Loyca.ai</h1>
                <img
                    src="/loyca/logo.png"
                    alt="logo"
                    class="absolute -right-2 -top-2 pointer-events-none z-2 w-16"
                />
            </div>
            <p class="text-base text-muted-foreground font-pixelify">
                AI companion
            </p>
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

                        Developer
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
                <DeveloperSection />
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
