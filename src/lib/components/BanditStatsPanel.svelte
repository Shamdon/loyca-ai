<script lang="ts">
    import { invoke } from "@tauri-apps/api/core";
    import { onMount } from "svelte";
    import type { BanditStat } from "$lib/types";
    import Button from "$lib/components/ui/button/button.svelte";
    import {
        Dialog,
        DialogContent,
        DialogDescription,
        DialogFooter,
        DialogHeader,
        DialogTitle,
        DialogTrigger,
    } from "$lib/components/ui/dialog";
    import { Card } from "$lib/components/ui/card";
    import {
        RotateCcw,
        TrendingUp,
        Target,
        Brain,
        TriangleAlert,
    } from "lucide-svelte";

    let banditStats = $state<BanditStat[]>([]);
    let isLoading = $state(false);
    let error = $state<string>("");
    let showRestartDialog = $state(false);
    let isRestarting = $state(false);

    // Computed statistics
    let totalStats = $derived(banditStats.length);
    let avgReward = $derived(
        totalStats > 0
            ? banditStats.reduce((sum, stat) => sum + stat.reward, 0) /
                  totalStats
            : 0,
    );
    let assistRate = $derived(
        totalStats > 0
            ? (banditStats.filter((stat) => stat.to_assist).length /
                  totalStats) *
                  100
            : 0,
    );
    let userStates = $derived(
        Array.from(new Set(banditStats.map((stat) => stat.user_state))),
    );

    async function loadBanditStats() {
        isLoading = true;
        error = "";
        try {
            banditStats = await invoke<BanditStat[]>("get_bandit_stats");
        } catch (err) {
            error = err instanceof Error ? err.message : String(err);
            console.error("Failed to load bandit stats:", err);
        } finally {
            isLoading = false;
        }
    }

    async function handleRestartBandit() {
        isRestarting = true;
        try {
            await invoke("restart_contextual_bandit");
            showRestartDialog = false;
            // Reload stats after restart
            await loadBanditStats();
        } catch (err) {
            error = err instanceof Error ? err.message : String(err);
            console.error("Failed to restart bandit:", err);
        } finally {
            isRestarting = false;
        }
    }

    function formatDate(dateStr: string): string {
        return new Date(dateStr).toLocaleString();
    }

    function getActionColor(action: string): string {
        switch (action.toLowerCase()) {
            case "accept":
                return "text-green-600 bg-green-50";
            case "dismiss":
                return "text-red-600 bg-red-50";
            case "omit":
                return "text-gray-600 bg-gray-50";
            default:
                return "text-blue-600 bg-blue-50";
        }
    }

    function getRewardColor(reward: number): string {
        if (reward > 0.5) return "text-green-600";
        if (reward > 0) return "text-yellow-600";
        return "text-red-600";
    }

    onMount(() => {
        loadBanditStats();
    });
</script>

<div class="space-y-6">
    <div class="flex items-center justify-between">
        <div>
            <h3 class="text-2xl font-bold tracking-tight">Bandit Statistics</h3>
            <p class="text-muted-foreground">
                Performance metrics and history of the contextual bandit
            </p>
        </div>
    </div>

    {#if error}
        <div class="p-4 rounded-lg bg-red-50 border border-red-200">
            <p class="text-red-800 font-medium">
                Error loading bandit statistics
            </p>
            <p class="text-red-600 text-sm mt-1">{error}</p>
        </div>
    {/if}

    <div class="flex gap-2">
        <Button
            variant="outline"
            onclick={loadBanditStats}
            disabled={isLoading}
        >
            {#if isLoading}
                Loading...
            {:else}
                Refresh
            {/if}
        </Button>
        <Button
            variant="destructive"
            onclick={() => (showRestartDialog = true)}
        >
            <RotateCcw class="w-4 h-4 mr-2" />
            Restart Bandit
        </Button>
        <Dialog
            bind:open={showRestartDialog}
            onOpenChange={(open) => (showRestartDialog = open)}
        >
            <DialogContent class="sm:max-w-[425px]">
                <DialogHeader>
                    <div class="flex items-center gap-3">
                        <div
                            class="flex h-10 w-10 items-center justify-center rounded-full bg-amber-100"
                        >
                            <TriangleAlert class="h-5 w-5 text-amber-600" />
                        </div>
                        <div>
                            <DialogTitle>Restart Contextual Bandit</DialogTitle>
                            <DialogDescription class="mt-1">
                                This will permanently delete all bandit
                                statistics and the trained model. A new model
                                will be initialized from scratch. This action
                                cannot be undone.
                            </DialogDescription>
                        </div>
                    </div>
                </DialogHeader>
                <DialogFooter class="gap-2">
                    <Button
                        variant="outline"
                        onclick={() => (showRestartDialog = false)}
                        disabled={isRestarting}
                    >
                        Cancel
                    </Button>
                    <Button
                        variant="destructive"
                        onclick={handleRestartBandit}
                        disabled={isRestarting}
                    >
                        {#if isRestarting}
                            Restarting...
                        {:else}
                            Restart Bandit
                        {/if}
                    </Button>
                </DialogFooter>
            </DialogContent>
        </Dialog>
    </div>

    <!-- Summary Cards -->
    <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
        <Card class="p-4">
            <div class="flex items-center gap-3">
                <div class="p-2 bg-blue-100 rounded-lg">
                    <Target class="w-5 h-5 text-blue-600" />
                </div>
                <div>
                    <p class="text-sm text-muted-foreground">Total Decisions</p>
                    <p class="text-2xl font-bold">{totalStats}</p>
                </div>
            </div>
        </Card>

        <Card class="p-4">
            <div class="flex items-center gap-3">
                <div class="p-2 bg-green-100 rounded-lg">
                    <TrendingUp class="w-5 h-5 text-green-600" />
                </div>
                <div>
                    <p class="text-sm text-muted-foreground">Avg Reward</p>
                    <p class="text-2xl font-bold">{avgReward.toFixed(3)}</p>
                </div>
            </div>
        </Card>

        <Card class="p-4">
            <div class="flex items-center gap-3">
                <div class="p-2 bg-purple-100 rounded-lg">
                    <Brain class="w-5 h-5 text-purple-600" />
                </div>
                <div>
                    <p class="text-sm text-muted-foreground">Assist Rate</p>
                    <p class="text-2xl font-bold">{assistRate.toFixed(1)}%</p>
                </div>
            </div>
        </Card>

        <Card class="p-4">
            <div class="flex items-center gap-3">
                <div class="p-2 bg-orange-100 rounded-lg">
                    <Target class="w-5 h-5 text-orange-600" />
                </div>
                <div>
                    <p class="text-sm text-muted-foreground">User States</p>
                    <p class="text-2xl font-bold">{userStates.length}</p>
                </div>
            </div>
        </Card>
    </div>

    <!-- Statistics Table -->
    {#if totalStats > 0}
        <Card class="p-6">
            <h4 class="text-lg font-semibold mb-4">Decision History</h4>
            <div class="overflow-x-auto">
                <table class="w-full text-sm">
                    <thead>
                        <tr class="border-b">
                            <th class="text-left p-3 font-medium">Timestamp</th>
                            <th class="text-left p-3 font-medium">User State</th
                            >
                            <th class="text-left p-3 font-medium">Decision</th>
                            <th class="text-left p-3 font-medium"
                                >User Action</th
                            >
                            <th class="text-left p-3 font-medium">Reward</th>
                        </tr>
                    </thead>
                    <tbody>
                        {#each banditStats.slice(0, 50) as stat}
                            <tr class="border-b hover:bg-gray-50">
                                <td class="p-3 text-xs text-muted-foreground">
                                    {formatDate(stat.created_at)}
                                </td>
                                <td class="p-3">
                                    <span
                                        class="px-2 py-1 bg-blue-50 text-blue-700 rounded-full text-xs font-medium"
                                    >
                                        {stat.user_state}
                                    </span>
                                </td>
                                <td class="p-3">
                                    <span
                                        class="px-2 py-1 rounded-full text-xs font-medium {stat.to_assist
                                            ? 'bg-green-50 text-green-700'
                                            : 'bg-gray-50 text-gray-700'}"
                                    >
                                        {stat.to_assist
                                            ? "Assist"
                                            : "No Assist"}
                                    </span>
                                </td>
                                <td class="p-3">
                                    <span
                                        class="px-2 py-1 rounded-full text-xs font-medium {getActionColor(
                                            stat.user_action,
                                        )}"
                                    >
                                        {stat.user_action}
                                    </span>
                                </td>
                                <td
                                    class="p-3 font-mono text-sm {getRewardColor(
                                        stat.reward,
                                    )}"
                                >
                                    {stat.reward.toFixed(3)}
                                </td>
                            </tr>
                        {/each}
                    </tbody>
                </table>
                {#if banditStats.length > 50}
                    <p class="text-center text-muted-foreground text-sm mt-4">
                        Showing latest 50 entries out of {totalStats} total
                    </p>
                {/if}
            </div>
        </Card>
    {:else if !isLoading}
        <Card class="p-8 text-center">
            <Brain class="w-12 h-12 mx-auto mb-4 text-muted-foreground" />
            <h4 class="text-lg font-semibold mb-2">No Statistics Available</h4>
            <p class="text-muted-foreground">
                The contextual bandit hasn't made any decisions yet. Statistics
                will appear here once the bandit starts making decisions.
            </p>
        </Card>
    {/if}
</div>
