<script lang="ts">
    import { createEventDispatcher } from "svelte";
    import { Button } from "$lib/components/ui/button";
    import * as Card from "$lib/components/ui/card";
    import * as Select from "$lib/components/ui/select";
    import { Input } from "$lib/components/ui/input";
    import { Label } from "$lib/components/ui/label";

    import {
        Camera,
        Monitor,
        Sparkles,
        Trash2,
        AppWindow,
    } from "lucide-svelte";

    let {
        customPrompt = $bindable(),

        isAnalyzing,
        hasContent = $bindable(),
        onTakeScreenshot,
        onAnalyze,
        onClear,
    } = $props<{
        customPrompt: string;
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
        <div class="grid w-full items-center gap-1.5">
            <Label for="prompt">Custom Prompt (optional)</Label>
            <Input
                id="prompt"
                type="text"
                placeholder="e.g., What is in this image?"
                bind:value={customPrompt}
            />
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
