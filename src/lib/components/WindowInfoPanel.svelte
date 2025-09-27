<script lang="ts">
    import type { AppData, WindowInfoData } from "$lib/types";
    import { invoke } from "@tauri-apps/api/core";
    import { onMount } from "svelte";
    import Button from "$lib/components/ui/button/button.svelte";
    import {
        ChevronDown,
        ChevronRight,
        Eye,
        Clock,
        Tag,
        FileText,
        Image,
    } from "lucide-svelte";

    let apps = $state<AppData[]>([]);
    let selectedApp = $state<AppData | null>(null);
    let windowInfo = $state<WindowInfoData[]>([]);
    let loading = $state(false);
    let error = $state("");
    let expandedWindows = $state<Set<number>>(new Set());
    let windowLimit = $state(10);
    let showAllApps = $state(false);

    async function loadApps() {
        try {
            loading = true;
            error = "";
            apps = await invoke<AppData[]>("get_all_apps");
        } catch (err) {
            console.error("Failed to load apps:", err);
            error = err instanceof Error ? err.message : String(err);
        } finally {
            loading = false;
        }
    }

    async function loadWindowInfo(app: AppData) {
        try {
            loading = true;
            error = "";
            selectedApp = app;
            windowInfo = await invoke<WindowInfoData[]>(
                "get_window_info_by_pid",
                {
                    pid: app.pid,
                    limit: windowLimit,
                },
            );
        } catch (err) {
            console.error("Failed to load window info:", err);
            error = err instanceof Error ? err.message : String(err);
            windowInfo = [];
        } finally {
            loading = false;
        }
    }

    async function refreshApps() {
        await loadApps();
        if (selectedApp) {
            // Reload window info for selected app
            await loadWindowInfo(selectedApp);
        }
    }

    function loadMoreWindows() {
        windowLimit += 10;
        if (selectedApp) {
            loadWindowInfo(selectedApp);
        }
    }

    function toggleWindowExpanded(index: number) {
        if (expandedWindows.has(index)) {
            expandedWindows.delete(index);
        } else {
            expandedWindows.add(index);
        }
        expandedWindows = new Set(expandedWindows);
    }

    function formatDate(dateString: string): string {
        return new Date(dateString).toLocaleString();
    }

    function formatDuration(seconds: number): string {
        const hours = Math.floor(seconds / 3600);
        const minutes = Math.floor((seconds % 3600) / 60);
        const secs = seconds % 60;

        if (hours > 0) {
            return `${hours}h ${minutes}m ${secs}s`;
        } else if (minutes > 0) {
            return `${minutes}m ${secs}s`;
        } else {
            return `${secs}s`;
        }
    }

    onMount(() => {
        loadApps();
    });
</script>

<div class="max-w-6xl mx-auto space-y-8">
    <div>
        <h2 class="text-3xl font-bold tracking-tight mb-2">
            Window Information
        </h2>
        <p class="text-muted-foreground mb-6">
            Browse window information and screenshots stored in the database
        </p>

        <div class="flex gap-2 mb-4">
            <Button
                variant="outline"
                size="sm"
                onclick={refreshApps}
                disabled={loading}
            >
                Refresh Data
            </Button>
            <Button
                variant="outline"
                size="sm"
                onclick={() => (showAllApps = !showAllApps)}
            >
                {showAllApps ? "Show Recent" : "Show All"}
            </Button>
        </div>
    </div>

    {#if error}
        <div class="bg-red-50 border border-red-200 rounded-lg p-4">
            <p class="text-red-700 font-medium">Error</p>
            <p class="text-red-600 text-sm">{error}</p>
        </div>
    {/if}

    <!-- App Selection -->
    <div class="bg-white border border-gray-200 rounded-lg p-6">
        <h3 class="text-lg font-semibold mb-4 flex items-center gap-2">
            <FileText class="w-5 h-5" />
            Applications
        </h3>

        {#if loading && apps.length === 0}
            <div class="flex items-center justify-center py-8">
                <div
                    class="animate-spin rounded-full h-8 w-8 border-b-2 border-primary"
                ></div>
            </div>
        {:else if apps.length === 0}
            <p class="text-muted-foreground">
                No applications found in the database.
            </p>
        {:else}
            <div class="text-sm text-muted-foreground mb-2">
                Showing {showAllApps ? apps.length : Math.min(apps.length, 10)} of
                {apps.length} applications
            </div>
            <div class="grid gap-2">
                {#each showAllApps ? apps : apps.slice(0, 10) as app (app.pid)}
                    <div
                        class="border border-gray-200 rounded-lg p-4 hover:bg-gray-50 transition-colors"
                    >
                        <div class="flex items-center justify-between">
                            <div class="flex-1">
                                <h4 class="font-medium">{app.process_name}</h4>
                                <div class="text-sm text-muted-foreground mt-1">
                                    <span>PID: {app.pid}</span>
                                    <span class="mx-2">•</span>
                                    <span
                                        >Focus: {formatDuration(
                                            app.focus_time,
                                        )}</span
                                    >
                                    <span class="mx-2">•</span>
                                    <span
                                        >Total: {formatDuration(
                                            app.cumulative_focus_time,
                                        )}</span
                                    >
                                </div>
                                <div class="text-xs text-muted-foreground mt-1">
                                    Last updated: {formatDate(app.updated_at)}
                                </div>
                            </div>
                            <Button
                                variant="outline"
                                size="sm"
                                onclick={() => loadWindowInfo(app)}
                                disabled={loading}
                                class="flex items-center gap-2"
                            >
                                <Eye class="w-4 h-4" />
                                View Windows
                            </Button>
                        </div>
                    </div>
                {/each}
            </div>
        {/if}
    </div>

    <!-- Window Information -->
    {#if selectedApp}
        <div class="bg-white border border-gray-200 rounded-lg p-6">
            <div class="flex items-center justify-between mb-4">
                <h3 class="text-lg font-semibold flex items-center gap-2">
                    <Image class="w-5 h-5" />
                    Windows for {selectedApp.process_name} (PID: {selectedApp.pid})
                </h3>
                <Button
                    variant="outline"
                    size="sm"
                    onclick={() => selectedApp && loadWindowInfo(selectedApp)}
                    disabled={loading}
                >
                    Refresh Windows
                </Button>
            </div>

            {#if loading && windowInfo.length === 0}
                <div class="flex items-center justify-center py-8">
                    <div
                        class="animate-spin rounded-full h-8 w-8 border-b-2 border-primary"
                    ></div>
                </div>
            {:else if windowInfo.length === 0}
                <p class="text-muted-foreground">
                    No window information found for this application.
                </p>
            {:else}
                <div class="flex justify-between items-center mb-4">
                    <p class="text-sm text-muted-foreground">
                        Showing {windowInfo.length} window{windowInfo.length !==
                        1
                            ? "s"
                            : ""}
                    </p>
                    {#if windowInfo.length >= windowLimit}
                        <Button
                            variant="outline"
                            size="sm"
                            onclick={loadMoreWindows}
                            disabled={loading}
                        >
                            Load More
                        </Button>
                    {/if}
                </div>
                <div class="space-y-4">
                    {#each windowInfo as window, index (window.created_at)}
                        <div
                            class="border border-gray-200 rounded-lg overflow-hidden"
                        >
                            <button
                                class="w-full px-4 py-3 text-left hover:bg-gray-50 transition-colors flex items-center justify-between"
                                onclick={() => toggleWindowExpanded(index)}
                            >
                                <div class="flex-1">
                                    <div class="font-medium">
                                        {window.title}
                                    </div>
                                    <div
                                        class="text-sm text-muted-foreground mt-1 flex items-center gap-4"
                                    >
                                        <span class="flex items-center gap-1">
                                            <Clock class="w-3 h-3" />
                                            {formatDate(window.created_at)}
                                        </span>
                                        <span class="flex items-center gap-1">
                                            <Tag class="w-3 h-3" />
                                            {window.llm_category}
                                        </span>
                                    </div>
                                </div>
                                {#if expandedWindows.has(index)}
                                    <ChevronDown class="w-5 h-5" />
                                {:else}
                                    <ChevronRight class="w-5 h-5" />
                                {/if}
                            </button>

                            {#if expandedWindows.has(index)}
                                <div class="px-4 pb-4 border-t border-gray-100">
                                    <div class="grid md:grid-cols-2 gap-6 mt-4">
                                        <!-- Screenshot -->
                                        <div class="relative">
                                            <h4 class="font-medium mb-2">
                                                Screenshot
                                            </h4>
                                            {#if window.screenshot_url}
                                                <div
                                                    class="border border-gray-200 rounded-lg overflow-hidden"
                                                >
                                                    <button
                                                        type="button"
                                                        class="w-full"
                                                        onclick={() => {
                                                            // Open screenshot in new window/tab
                                                            const newWindow =
                                                                globalThis.open(
                                                                    "",
                                                                    "_blank",
                                                                );
                                                            if (newWindow) {
                                                                newWindow
                                                                    .document
                                                                    .write(`
                                                                    <html>
                                                                        <head><title>Screenshot - ${window.title}</title></head>
                                                                        <body style="margin:0;padding:20px;background:#f5f5f5;">
                                                                            <img src="${window.screenshot_url}" style="max-width:100%;height:auto;display:block;margin:0 auto;background:white;border:1px solid #ddd;">
                                                                        </body>
                                                                    </html>
                                                                `);
                                                            }
                                                        }}
                                                    >
                                                        <img
                                                            src={window.screenshot_url}
                                                            alt="Window screenshot for {window.title}"
                                                            class="w-full h-auto max-h-64 object-contain bg-gray-50 cursor-pointer hover:scale-105 transition-transform"
                                                            loading="lazy"
                                                        />
                                                    </button>
                                                    <div
                                                        class="absolute inset-0 bg-black/0 hover:bg-black/10 transition-colors flex items-center justify-center opacity-0 hover:opacity-100"
                                                    >
                                                        <span
                                                            class="bg-white/90 px-2 py-1 rounded text-xs"
                                                            >Click to enlarge</span
                                                        >
                                                    </div>
                                                </div>
                                            {:else}
                                                <div
                                                    class="border border-gray-200 rounded-lg p-8 text-center text-muted-foreground bg-gray-50"
                                                >
                                                    <Image
                                                        class="w-8 h-8 mx-auto mb-2 opacity-50"
                                                    />
                                                    No screenshot available
                                                </div>
                                            {/if}
                                        </div>

                                        <!-- Details -->
                                        <div class="space-y-4">
                                            <div>
                                                <h4 class="font-medium mb-2">
                                                    Description
                                                </h4>
                                                <p
                                                    class="text-sm text-gray-700 bg-gray-50 p-3 rounded border"
                                                >
                                                    {window.llm_description ||
                                                        "No description available"}
                                                </p>
                                            </div>

                                            <div>
                                                <h4 class="font-medium mb-2">
                                                    Keywords
                                                </h4>
                                                <div
                                                    class="flex flex-wrap gap-1"
                                                >
                                                    {#each (window.llm_keywords || "")
                                                        .split(",")
                                                        .filter( (k) => k.trim(), ) as keyword}
                                                        <span
                                                            class="bg-blue-100 text-blue-800 text-xs px-2 py-1 rounded"
                                                        >
                                                            {keyword.trim()}
                                                        </span>
                                                    {:else}
                                                        <span
                                                            class="text-sm text-muted-foreground"
                                                            >No keywords</span
                                                        >
                                                    {/each}
                                                </div>
                                            </div>

                                            <div>
                                                <h4 class="font-medium mb-2">
                                                    Category
                                                </h4>
                                                <span
                                                    class="inline-flex items-center px-2.5 py-0.5 rounded-full text-xs font-medium bg-green-100 text-green-800"
                                                >
                                                    {window.llm_category ||
                                                        "Uncategorized"}
                                                </span>
                                            </div>

                                            <div>
                                                <h4 class="font-medium mb-2">
                                                    Metadata
                                                </h4>
                                                <div
                                                    class="text-sm text-gray-600 space-y-1"
                                                >
                                                    <div>
                                                        Focus time: {formatDuration(
                                                            window.focus_time,
                                                        )}
                                                    </div>
                                                    <div>
                                                        Process: {window.process_name}
                                                    </div>
                                                    <div>
                                                        App PID: {window.app_pid}
                                                    </div>
                                                </div>
                                            </div>
                                        </div>
                                    </div>
                                </div>
                            {/if}
                        </div>
                    {/each}
                </div>
            {/if}
        </div>
    {/if}
</div>
