<script lang="ts">
    import { createEventDispatcher } from "svelte";
    import { Button } from "$lib/components/ui/button";
    import * as Card from "$lib/components/ui/card";
    import * as Select from "$lib/components/ui/select";
    import { Input } from "$lib/components/ui/input";
    import { Label } from "$lib/components/ui/label";
    import * as Alert from "$lib/components/ui/alert";

    import { SendHorizontalIcon, Square, Terminal } from "lucide-svelte";

    let {
        customPrompt = $bindable(),
        isAnalyzing,
        isStreaming = $bindable(),
        error,
        onSend,
        onStop,
    } = $props<{
        customPrompt: string;
        isAnalyzing: boolean;
        isStreaming: boolean;
        error: string;
        onSend: () => void;
        onStop: () => void;
    }>();
</script>

<div class="w-full">
    {#if error}
        <Alert.Root variant="destructive">
            <Terminal class="h-4 w-4" />
            <Alert.Title>Error</Alert.Title>
            <Alert.Description>{error}</Alert.Description>
        </Alert.Root>
    {/if}
    <form class="flex flex-rows w-full items-center gap-1.5">
        <Input
            disabled={isAnalyzing}
            id="prompt"
            type="text"
            placeholder="Say something..."
            bind:value={customPrompt}
        />
        {#if isAnalyzing}
            <Button variant="destructive" onclick={() => onStop()}>
                <Square class="h-4 w-4" />
            </Button>
        {:else}
            <Button
                type="submit"
                onclick={() => onSend()}
                disabled={isAnalyzing}
            >
                <SendHorizontalIcon class="h-4 w-4" />
            </Button>
        {/if}
    </form>
</div>
