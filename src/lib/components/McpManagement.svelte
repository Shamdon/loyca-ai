<script lang="ts">
    import { invoke } from "@tauri-apps/api/core";
    import { onMount } from "svelte";
    import Button from "$lib/components/ui/button/button.svelte";
    import Card from "$lib/components/ui/card/card.svelte";
    import CardContent from "$lib/components/ui/card/card-content.svelte";
    import CardHeader from "$lib/components/ui/card/card-header.svelte";
    import CardTitle from "$lib/components/ui/card/card-title.svelte";
    import Input from "$lib/components/ui/input/input.svelte";
    import Label from "$lib/components/ui/label/label.svelte";
    import Textarea from "$lib/components/ui/textarea/textarea.svelte";
    import * as Accordion from "$lib/components/ui/accordion";
    import type { McpServerConfig, McpTool } from "$lib/types";
    import { Plus, Trash2, Play, Square, Settings } from "lucide-svelte";
    import AlertModal from "./AlertModal.svelte";

    let servers = $state<string[]>([]);
    let serverStatuses = $state<Record<string, boolean>>({});
    let serverConfigs = $state<Record<string, McpServerConfig>>({});
    let serverTools = $state<Record<string, McpTool[]>>({});
    let showDeleteModal = $state(false);
    let serverToDelete = $state<string>("");
    let loading = $state(false);
    let error = $state("");

    // Form state for adding new server
    let showAddForm = $state(false);
    let newServerName = $state("");
    let newServerCommand = $state("");
    let newServerArgs = $state("");
    let newServerEnvs = $state("");

    async function loadServers() {
        loading = true;
        error = "";

        try {
            // Load server list
            servers = await invoke<string[]>("list_mcp_servers");

            // Load status and config for each server
            const statusPromises = servers.map(async (name) => {
                try {
                    const [status, config, tools] = await Promise.all([
                        invoke<boolean>("is_mcp_server_running", { name }),
                        invoke<McpServerConfig | null>(
                            "get_mcp_server_config",
                            { name },
                        ),
                        invoke<McpTool[]>("list_mcp_tools", {
                            serverName: name,
                        }).catch(() => []),
                    ]);

                    serverStatuses[name] = status;
                    if (config) {
                        serverConfigs[name] = config;
                    }
                    serverTools[name] = tools;
                } catch (err) {
                    console.error(
                        `Failed to load data for server ${name}:`,
                        err,
                    );
                }
            });

            await Promise.all(statusPromises);
        } catch (err) {
            console.error("Failed to load MCP servers:", err);
            error = err instanceof Error ? err.message : String(err);
        } finally {
            loading = false;
        }
    }

    async function addServer() {
        if (!newServerName.trim() || !newServerCommand.trim()) {
            error = "Server name and command are required";
            return;
        }

        loading = true;
        error = "";

        try {
            const args = newServerArgs.trim()
                ? newServerArgs.split(/\s+/).filter((arg) => arg.length > 0)
                : [];

            const envs = newServerEnvs.trim()
                ? parseEnvVars(newServerEnvs)
                : undefined;

            await invoke("add_mcp_server", {
                name: newServerName.trim(),
                command: newServerCommand.trim(),
                args,
                envs,
            });

            // Reset form
            newServerName = "";
            newServerCommand = "";
            newServerArgs = "";
            newServerEnvs = "";
            showAddForm = false;

            // Reload servers
            await loadServers();
        } catch (err) {
            console.error("Failed to add MCP server:", err);
            error = err instanceof Error ? err.message : String(err);
        } finally {
            loading = false;
        }
    }

    function confirmDeleteServer(name: string) {
        serverToDelete = name;
        showDeleteModal = true;
    }

    async function handleDeleteConfirm() {
        if (!serverToDelete) return;

        loading = true;
        error = "";

        try {
            await invoke("remove_mcp_server", { name: serverToDelete });
            await loadServers();
        } catch (err) {
            console.error("Failed to remove MCP server:", err);
            error = err instanceof Error ? err.message : String(err);
        } finally {
            loading = false;
            showDeleteModal = false;
            serverToDelete = "";
        }
    }

    function parseEnvVars(envString: string): Record<string, string> {
        const envs: Record<string, string> = {};
        const lines = envString.split("\n").filter((line) => line.trim());

        for (const line of lines) {
            const [key, ...valueParts] = line.split("=");
            if (key && valueParts.length > 0) {
                envs[key.trim()] = valueParts.join("=").trim();
            }
        }

        return envs;
    }

    function formatEnvVars(envs: Record<string, string>): string {
        return Object.entries(envs)
            .map(([key, value]) => `${key}=${value}`)
            .join("\n");
    }

    onMount(() => {
        loadServers();
    });
</script>

<div class="space-y-6">
    <div class="flex items-center justify-between">
        <div>
            <h2 class="text-3xl font-bold tracking-tight mb-2">
                MCP Server Management
            </h2>
            <p class="text-muted-foreground">
                Manage Model Context Protocol servers and their tools
            </p>
        </div>

        <Button
            onclick={() => (showAddForm = !showAddForm)}
            class="flex items-center gap-2"
        >
            <Plus class="w-4 h-4" />
            Add Server
        </Button>
    </div>

    {#if error}
        <div class="bg-red-50 border border-red-200 rounded-lg p-4">
            <p class="text-red-800">{error}</p>
        </div>
    {/if}

    {#if showAddForm}
        <Card>
            <CardHeader>
                <CardTitle>Add New MCP Server</CardTitle>
            </CardHeader>
            <CardContent class="space-y-4">
                <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
                    <div class="space-y-2">
                        <Label for="server-name">Server Name</Label>
                        <Input
                            id="server-name"
                            bind:value={newServerName}
                            placeholder="e.g., filesystem"
                        />
                    </div>
                    <div class="space-y-2">
                        <Label for="server-command">Command</Label>
                        <Input
                            id="server-command"
                            bind:value={newServerCommand}
                            placeholder="e.g., npx"
                        />
                    </div>
                </div>

                <div class="space-y-2">
                    <Label for="server-args">Arguments</Label>
                    <Input
                        id="server-args"
                        bind:value={newServerArgs}
                        placeholder="e.g., -y @modelcontextprotocol/server-filesystem ."
                    />
                </div>

                <div class="space-y-2">
                    <Label for="server-envs"
                        >Environment Variables (optional)</Label
                    >
                    <Textarea
                        id="server-envs"
                        bind:value={newServerEnvs}
                        placeholder="KEY1=value1&#10;KEY2=value2"
                        rows={3}
                    />
                </div>

                <div class="flex gap-2">
                    <Button onclick={addServer} disabled={loading}>
                        {loading ? "Adding..." : "Add Server"}
                    </Button>
                    <Button
                        variant="outline"
                        onclick={() => (showAddForm = false)}
                    >
                        Cancel
                    </Button>
                </div>
            </CardContent>
        </Card>
    {/if}

    {#if loading && servers.length === 0}
        <div class="text-center py-8">
            <p class="text-muted-foreground">Loading servers...</p>
        </div>
    {:else if servers.length === 0}
        <div class="text-center py-8">
            <p class="text-muted-foreground">No MCP servers configured</p>
        </div>
    {:else}
        <div class="grid gap-6">
            {#each servers as serverName}
                {@const config = serverConfigs[serverName]}
                {@const isRunning = serverStatuses[serverName]}
                {@const tools = serverTools[serverName] || []}

                <Card>
                    <CardHeader>
                        <div class="flex items-center justify-between">
                            <div class="flex items-center gap-2">
                                <CardTitle class="text-xl font-semibold"
                                    >{serverName}</CardTitle
                                >
                                <div class="flex items-center gap-2">
                                    <div
                                        class="w-2 h-2 rounded-full {isRunning
                                            ? 'bg-green-500'
                                            : 'bg-red-500'}"
                                    ></div>
                                    <span class="text-sm text-muted-foreground">
                                        {isRunning ? "Running" : "Stopped"}
                                    </span>
                                </div>
                            </div>

                            <Button
                                variant="outline"
                                size="sm"
                                onclick={() => confirmDeleteServer(serverName)}
                                class="text-red-600 hover:text-red-700"
                            >
                                <Trash2 class="w-4 h-4" />
                            </Button>
                        </div>
                    </CardHeader>

                    <CardContent>
                        {#if config}
                            <div
                                class="px-8 grid grid-cols-1 gap-4 sm:grid-cols-2"
                            >
                                <div>
                                    <Label class="text-sm font-medium"
                                        >Command</Label
                                    >
                                    <p
                                        class="text-sm text-muted-foreground font-mono"
                                    >
                                        {config.command}
                                    </p>
                                </div>

                                {#if config.args.length > 0}
                                    <div>
                                        <Label class="text-sm font-medium"
                                            >Arguments</Label
                                        >
                                        <p
                                            class="text-sm text-muted-foreground font-mono"
                                        >
                                            {config.args.join(" ")}
                                        </p>
                                    </div>
                                {/if}
                            </div>

                            {#if config.envs && Object.keys(config.envs).length > 0}
                                <div>
                                    <Label class="text-sm font-medium"
                                        >Environment Variables</Label
                                    >
                                    <div class="mt-2 space-y-1">
                                        {#each Object.entries(config.envs) as [key, value]}
                                            <p
                                                class="text-sm text-muted-foreground font-mono"
                                            >
                                                {key}={value}
                                            </p>
                                        {/each}
                                    </div>
                                </div>
                            {/if}
                        {/if}

                        {#if tools.length > 0}
                            <Accordion.Root type="single">
                                <Accordion.Item value="item-1">
                                    <Accordion.Trigger
                                        class="text-base font-medium"
                                    >
                                        Available Tools ({tools.length})
                                    </Accordion.Trigger>

                                    <Accordion.Content>
                                        <div
                                            class="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3 max-h-80 overflow-auto"
                                        >
                                            {#each tools as tool}
                                                <div
                                                    class="p-2 bg-gray-50 rounded border"
                                                >
                                                    <p
                                                        class="text-sm font-medium"
                                                    >
                                                        {tool.name}
                                                    </p>
                                                    {#if tool.description}
                                                        <p
                                                            class="text-xs text-muted-foreground mt-1 max-h-32 overflow-auto"
                                                        >
                                                            {tool.description}
                                                        </p>
                                                    {/if}
                                                </div>
                                            {/each}
                                        </div>
                                    </Accordion.Content>
                                </Accordion.Item>
                            </Accordion.Root>
                        {:else if isRunning}
                            <p class="text-sm text-muted-foreground">
                                No tools available
                            </p>
                        {/if}
                    </CardContent>
                </Card>
            {/each}
        </div>
    {/if}

    <div class="flex justify-center pt-4">
        <Button variant="outline" onclick={loadServers} disabled={loading}>
            {loading ? "Refreshing..." : "Refresh"}
        </Button>
    </div>

    <AlertModal
        bind:open={showDeleteModal}
        title="Delete MCP Server"
        description={`Are you sure you want to remove server "${serverToDelete}"? This action cannot be undone.`}
        buttonLabel="Delete Server"
        onConfirm={handleDeleteConfirm}
        onOpenChange={(open) => {
            showDeleteModal = open;
            if (!open) serverToDelete = "";
        }}
    />
</div>
