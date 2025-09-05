<script lang="ts">
    import { Button } from "$lib/components/ui/button";
    import { Input } from "$lib/components/ui/input";

    import { SendHorizontalIcon, Square, Terminal } from "lucide-svelte";

    let {
        customPrompt = $bindable(),
        isAnalyzing,
        isStreaming = $bindable(),
        onSend,
        onStop,
    } = $props<{
        customPrompt: string;
        isAnalyzing: boolean;
        isStreaming: boolean;
        onSend: () => void;
        onStop: () => void;
    }>();
</script>

<div class="w-full">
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
