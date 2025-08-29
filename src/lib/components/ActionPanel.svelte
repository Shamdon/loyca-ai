<script lang="ts">
    import { createEventDispatcher } from "svelte";
    import { Button } from "$lib/components/ui/button";
    import * as Card from "$lib/components/ui/card";
    import * as Select from "$lib/components/ui/select";
    import { Label } from "$lib/components/ui/label";
    import { Switch } from "$lib/components/ui/switch";
    import {
        Camera,
        Monitor,
        Sparkles,
        Trash2,
        AppWindow,
    } from "lucide-svelte";

    let {
        screenshotMode = $bindable(),
        autoScreenshotEnabled = $bindable(),
        isAnalyzing,
        hasContent = $bindable(),
        onTakeScreenshot,
        onAnalyze,
        onClear,
    } = $props<{
        screenshotMode: "manual" | "auto-analyze";
        autoScreenshotEnabled: boolean;
        isAnalyzing: boolean;
        hasContent: boolean;
        onTakeScreenshot: (mode: "fullscreen" | "window") => void;
        onAnalyze: () => void;
        onClear: () => void;
    }>();
</script>

<Card.Root>
    <Card.Header>
        <Card.Title>Actions</Card.Title>
        <Card.Description
            >Capture your screen and send it for analysis.
        </Card.Description>
    </Card.Header>
    <Card.Content class="space-y-4">
        <div class="grid grid-cols-2 gap-4">
            <Button
                variant="outline"
                class="w-full"
                onclick={() => onTakeScreenshot("fullscreen")}
            >
                <Monitor class="mr-2 h-4 w-4" />
                Full Screen
            </Button>
            <Button
                variant="outline"
                class="w-full"
                onclick={() => onTakeScreenshot("window")}
            >
                <AppWindow class="mr-2 h-4 w-4" />
                Active Window
            </Button>
        </div>

        <div class="space-y-1.5">
            <Label for="screenshot-mode">Analysis Mode</Label>
            <Select.Root type="single" bind:value={screenshotMode}>
                <Select.Trigger id="screenshot-mode">
                    {screenshotMode === "manual"
                        ? "Manual Analysis"
                        : "Auto-Analyze on Capture"}
                </Select.Trigger>
                <Select.Content>
                    <Select.Item value="manual">Manual Analysis</Select.Item>
                    <Select.Item value="auto-analyze"
                        >Auto-Analyze on Capture</Select.Item
                    >
                </Select.Content>
            </Select.Root>
        </div>

        <div class="flex items-center space-x-2 rounded-lg border p-4">
            <Switch id="auto-screenshot" bind:checked={autoScreenshotEnabled} />
            <Label for="auto-screenshot" class="flex flex-col">
                <span>Auto-Screenshot</span>
                <span class="font-normal text-muted-foreground"
                    >Automatically capture active window.</span
                >
            </Label>
        </div>
    </Card.Content>
    <Card.Footer class="flex justify-between">
        <Button onclick={() => onAnalyze()} disabled={isAnalyzing}>
            <Sparkles class="mr-2 h-4 w-4" />
            {isAnalyzing ? "Analyzing Image" : "Call Model"}
        </Button>
        {#if hasContent}
            <Button variant="destructive" onclick={() => onClear()}>
                <Trash2 class="mr-2 h-4 w-4" />
                Clear
            </Button>
        {/if}
    </Card.Footer>
</Card.Root>
