<script lang="ts">
    import { Button } from "$lib/components/ui/button";
    import { Textarea } from "$lib/components/ui/textarea/index.js";

    import { SendHorizontalIcon, Square, Terminal } from "lucide-svelte";
    import { slide } from "svelte/transition";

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

<div
    class="absolute bottom-8 right-[110px] min-w-[300px] max-w-[500]"
    transition:slide={{ axis: "x" }}
>
    <form class="flex flex-rows w-full items-center gap-1.5">
        <Textarea
            disabled={isAnalyzing}
            id="prompt"
            placeholder="Say something..."
            bind:value={customPrompt}
            class="bg-white"
            onkeydown={(e) => {
                if (e.key === "Enter" && !e.shiftKey && customPrompt.trim()) {
                    e.preventDefault();
                    onSend();
                }
                if (e.key === "Enter" && customPrompt === "\n") {
                    customPrompt = "";
                    e.preventDefault();
                }
            }}
        />
        {#if isAnalyzing}
            <Button
                size="none"
                variant="destructive"
                onclick={() => onStop()}
                class="h-16 w-8 z-1"
            >
                <Square class="h-4 w-4" />
            </Button>
        {:else}
            <Button
                type="submit"
                size="none"
                onclick={() => onSend()}
                disabled={isAnalyzing}
                id="prompt"
                placeholder="Say something..."
                bind:value={customPrompt}
                class="bg-white flex-1"
                autoResize={true}
                onkeydown={(e) => {
                    if (
                        e.key === "Enter" &&
                        !e.shiftKey &&
                        customPrompt.trim()
                    ) {
                        e.preventDefault();
                        onSend();
                    }
                    if (e.key === "Enter" && customPrompt === "\n") {
                        customPrompt = "";
                        e.preventDefault();
                    }
                }}
            />
            {#if isAnalyzing}
                <Button
                    size="none"
                    variant="destructive"
                    onclick={() => onStop()}
                    class="h-16 w-8 z-1"
                >
                    <Square class="h-4 w-4" />
                </Button>
            {:else}
                <Button
                    type="submit"
                    size="none"
                    onclick={() => onSend()}
                    disabled={isAnalyzing}
                    class="border border-gray-500/50 hover:bg-gray-500/50 h-16 w-8 z-1"
                >
                    <SendHorizontalIcon class="h-4 w-4" />
                </Button>
            {/if}
        </form>
    </form>
</div>
