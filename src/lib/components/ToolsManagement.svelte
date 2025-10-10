<script lang="ts">
    import { invoke } from "@tauri-apps/api/core";
    import { onMount } from "svelte";
    import Button from "$lib/components/ui/button/button.svelte";
    import * as Card from "$lib/components/ui/card";
    import * as Select from "$lib/components/ui/select/index.js";
    import Input from "$lib/components/ui/input/input.svelte";
    import Label from "$lib/components/ui/label/label.svelte";
    import Textarea from "$lib/components/ui/textarea/textarea.svelte";
    import { Plus, Server, Play, Square, Info } from "lucide-svelte";
    import * as Tooltip from "$lib/components/ui/tooltip/index.js";
    import McpServerCard from "./McpServerCard.svelte";
    import LocalToolsCard from "./LocalToolsCard.svelte";

    let servers = $state<string[]>([]);
    let loading = $state(false);
    let error = $state("");

    // MCP Server state
    let mcpServerStatus = $state<{
        running: boolean;
        bind_address: string;
        server_info: {
            name: string;
            version: string;
        };
    } | null>(null);
    let mcpServerLoading = $state(false);

    // Form state for adding new server
    let showAddForm = $state(false);
    let newServerName = $state("");
    let newServerProtocol = $state<"stdio" | "streamable" | "sse">("stdio");
    let newServerCommand = $state("");
    let newServerArgs = $state("");
    let newServerEnvs = $state("");
    let newServerUrl = $state("");

    const protocolOptions = [
        { value: "stdio", label: "Stdio" },
        { value: "streamable", label: "Streamable HTTP" },
        { value: "sse", label: "Server-Sent Events" },
    ];

    async function loadServers() {
        loading = true;
        error = "";

        try {
            // Load server list
            servers = await invoke<string[]>("list_mcp_servers");
        } catch (err) {
            console.error("Failed to load MCP servers:", err);
            error = err instanceof Error ? err.message : String(err);
        } finally {
            loading = false;
        }
    }

    async function addServer() {
        // Validate required fields based on protocol
        if (!newServerName.trim()) {
            error = "Server name is required";
            return;
        }

        if (newServerProtocol === "stdio" && !newServerCommand.trim()) {
            error = "Command is required for stdio protocol";
            return;
        }

        if (
            (newServerProtocol === "streamable" ||
                newServerProtocol === "sse") &&
            !newServerUrl.trim()
        ) {
            error = "URL is required for streamable and SSE protocols";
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
                protocol: newServerProtocol,
                command: newServerCommand.trim() || undefined,
                args: args.length > 0 ? args : undefined,
                envs,
                url: newServerUrl.trim() || undefined,
            });

            // Reset form
            newServerName = "";
            newServerProtocol = "stdio";
            newServerCommand = "";
            newServerArgs = "";
            newServerEnvs = "";
            newServerUrl = "";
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

    async function loadMcpServerStatus() {
        mcpServerLoading = true;
        try {
            mcpServerStatus = await invoke("get_mcp_server_status");
        } catch (err) {
            console.error("Failed to get MCP server status:", err);
            mcpServerStatus = null;
        } finally {
            mcpServerLoading = false;
        }
    }

    async function startMcpServer() {
        mcpServerLoading = true;
        try {
            const result = await invoke<string>("start_mcp_server");
            console.log(result);
            await loadMcpServerStatus();
        } catch (err) {
            console.error("Failed to start MCP server:", err);
            error = err instanceof Error ? err.message : String(err);
        } finally {
            mcpServerLoading = false;
        }
    }

    async function stopMcpServer() {
        mcpServerLoading = true;
        try {
            const result = await invoke<string>("stop_mcp_server");
            console.log(result);
            // Wait a bit for the server to fully stop before checking status
            await new Promise((resolve) => setTimeout(resolve, 1000));
            await loadMcpServerStatus();
        } catch (err) {
            console.error("Failed to stop MCP server:", err);
            error = err instanceof Error ? err.message : String(err);
        } finally {
            mcpServerLoading = false;
        }
    }

    onMount(() => {
        loadServers();
        loadMcpServerStatus();
    });
</script>

<div class="space-y-6">
    <!-- MCP Server Section -->
    <div
        class="space-y-4 p-4 bg-gradient-to-r from-blue-50 to-indigo-50 border border-blue-200 rounded-lg"
    >
        <div class="flex items-center justify-between">
            <div class="flex items-center gap-2">
                <div>
                    <h2
                        class="text-3xl font-bold tracking-tight mb-2 text-blue-900"
                    >
                        MCP Server
                    </h2>
                    <p class="text-blue-700 font-medium">
                        Loyca.ai MCP Server - Exposes local tools via HTTP
                    </p>
                </div>
                <Tooltip.Provider>
                    <Tooltip.Root>
                        <Tooltip.Trigger>
                            <Info class="w-4 h-4 text-blue-600" />
                        </Tooltip.Trigger>
                        <Tooltip.Content>
                            <p class="max-w-xs">
                                This is Loyca's built-in MCP server that exposes
                                local tools (semantic search, OCR) to external
                                MCP clients via HTTP.
                            </p>
                        </Tooltip.Content>
                    </Tooltip.Root>
                </Tooltip.Provider>
            </div>

            <div class="flex items-center gap-2">
                <Button
                    variant="outline"
                    onclick={loadMcpServerStatus}
                    disabled={mcpServerLoading}
                    size="sm"
                >
                    {mcpServerLoading ? "Refreshing..." : "Refresh"}
                </Button>
                {#if mcpServerStatus?.running}
                    <Button
                        onclick={stopMcpServer}
                        disabled={mcpServerLoading}
                        variant="destructive"
                        class="flex items-center gap-2"
                    >
                        <Square class="w-4 h-4" />
                        {mcpServerLoading ? "Stopping..." : "Stop Server"}
                    </Button>
                {:else}
                    <Button
                        onclick={startMcpServer}
                        disabled={mcpServerLoading}
                        class="flex items-center gap-2"
                    >
                        <Play class="w-4 h-4" />
                        {mcpServerLoading ? "Starting..." : "Start Server"}
                    </Button>
                {/if}
            </div>
        </div>

        <Card.Root class="border-blue-300 bg-white/70">
            <Card.Header>
                <Card.Title class="flex items-center gap-2 text-blue-900">
                    <Server class="w-5 h-5 text-blue-600" />
                    Server Status
                </Card.Title>
            </Card.Header>
            <Card.Content>
                {#if mcpServerLoading}
                    <div class="flex items-center gap-2 text-muted-foreground">
                        <div
                            class="animate-spin rounded-full h-4 w-4 border-b-2 border-primary"
                        ></div>
                        Loading...
                    </div>
                {:else if mcpServerStatus}
                    <div class="space-y-3">
                        <div class="flex items-center justify-between">
                            <span class="font-medium">Status:</span>
                            <div class="flex items-center gap-2">
                                <div
                                    class={`w-2 h-2 rounded-full ${
                                        mcpServerStatus.running
                                            ? "bg-green-500"
                                            : "bg-red-500"
                                    }`}
                                ></div>
                                <span
                                    class={`px-2 py-1 rounded-full text-xs font-medium ${
                                        mcpServerStatus.running
                                            ? "bg-green-100 text-green-800"
                                            : "bg-red-100 text-red-800"
                                    }`}
                                >
                                    {mcpServerStatus.running
                                        ? "Running"
                                        : "Stopped"}
                                </span>
                            </div>
                        </div>
                        <div class="flex items-center justify-between">
                            <span class="font-medium">Address:</span>
                            <span
                                class="font-mono text-sm bg-gray-100 px-2 py-1 rounded"
                            >
                                {mcpServerStatus.bind_address}
                            </span>
                        </div>
                        <div class="flex items-center justify-between">
                            <span class="font-medium">Version:</span>
                            <span>{mcpServerStatus.server_info.version}</span>
                        </div>
                        {#if mcpServerStatus.running}
                            <div
                                class="mt-4 p-3 bg-gradient-to-r from-green-50 to-blue-50 border border-green-200 rounded-lg"
                            >
                                <p class="text-sm text-green-800 font-medium">
                                    <strong>🚀 Server is running!</strong>
                                </p>
                                <p class="text-sm text-blue-800 mt-2">
                                    <strong>Connection URL:</strong>
                                    <code
                                        class="bg-white px-2 py-1 rounded border font-mono text-xs"
                                        >http://{mcpServerStatus.bind_address}/mcp</code
                                    >
                                </p>
                                <p class="text-xs text-blue-600 mt-2">
                                    💡 Use this URL to connect MCP clients and
                                    access Loyca's semantic search and OCR tools
                                </p>
                            </div>
                        {:else}
                            <div
                                class="mt-4 p-3 bg-orange-50 border border-orange-200 rounded-lg"
                            >
                                <p class="text-sm text-orange-800">
                                    🛑 Server is stopped - click "Start Server"
                                    to begin accepting MCP connections
                                </p>
                            </div>
                        {/if}
                    </div>
                {:else}
                    <div class="text-muted-foreground">
                        Unable to get server status
                    </div>
                {/if}
            </Card.Content>
        </Card.Root>
    </div>

    <div class="border-t border-gray-200 my-6"></div>

    <!-- MCP Client Servers Section -->
    <div class="flex items-center justify-between">
        <div>
            <h2 class="text-3xl font-bold tracking-tight mb-2">
                MCP Client Servers
            </h2>
            <p class="text-muted-foreground">
                Manage external Model Context Protocol servers and their tools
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
        <Card.Root>
            <Card.Header>
                <Card.Title>Add New MCP Server</Card.Title>
            </Card.Header>
            <Card.Content class="space-y-4">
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
                        <Label for="server-protocol">Protocol</Label>
                        <Select.Root
                            type="single"
                            bind:value={newServerProtocol}
                        >
                            <Select.Trigger class="w-full"
                                >{protocolOptions.find(
                                    (option) =>
                                        option.value === newServerProtocol,
                                )?.label ?? "Select Protocol"}</Select.Trigger
                            >
                            <Select.Content>
                                {#each protocolOptions as option (option.value)}
                                    <Select.Item value={option.value}
                                        >{option.label}</Select.Item
                                    >
                                {/each}
                            </Select.Content>
                        </Select.Root>
                    </div>
                </div>

                {#if newServerProtocol === "stdio"}
                    <div class="space-y-2">
                        <Label for="server-command">Command</Label>
                        <Input
                            id="server-command"
                            bind:value={newServerCommand}
                            placeholder="e.g., npx"
                        />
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
                {:else}
                    <div class="space-y-2">
                        <Label for="server-url">
                            {newServerProtocol === "streamable"
                                ? "Streamable HTTP URL"
                                : "SSE URL"}
                        </Label>
                        <Input
                            id="server-url"
                            bind:value={newServerUrl}
                            placeholder={newServerProtocol === "streamable"
                                ? "e.g., http://localhost:3000/mcp"
                                : "e.g., http://localhost:3000/sse"}
                        />
                    </div>
                {/if}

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
            </Card.Content>
        </Card.Root>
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
                <McpServerCard
                    {serverName}
                    bind:error
                    {loading}
                    {loadServers}
                />
            {/each}
        </div>
    {/if}

    <div class="flex justify-center pt-4">
        <Button variant="outline" onclick={loadServers} disabled={loading}>
            {loading ? "Refreshing..." : "Refresh"}
        </Button>
    </div>

    <div class="border-t border-gray-200 my-6"></div>
    <div class="flex flex-col gap-y-2">
        <div>
            <h2 class="text-3xl font-bold tracking-tight mb-2">Local Tools</h2>
            <p class="text-muted-foreground">Manage Loyca.ai internal tools</p>
        </div>
        <LocalToolsCard bind:error {loading} {loadServers} />
    </div>
</div>
