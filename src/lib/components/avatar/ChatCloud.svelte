<script lang="ts">
    import { slide } from "svelte/transition";
    import { messageProcessor } from "$lib/utils/messageProcessor";
    import * as Alert from "$lib/components/ui/alert";
    import { Terminal } from "lucide-svelte";

    let {
        message = "",
        error = "",
        visible = false,
    } = $props<{ message: string; error: string; visible: boolean }>();

    let messageContentEl = $state<HTMLDivElement | null>(null);
    const CHAT_CLOUD_BOTTOM_OFFSET = 110;
    $effect(() => {
        if (messageContentEl && message) {
            messageProcessor.renderToElement(message, messageContentEl);
        }
    });
</script>

<div
    class="chat-cloud absolute bg-white/95 backdrop-blur-xl rounded-lg border border-black/10 p-4 overflow-y-auto min-w-[390px] max-w-[600px] max-h-[600px] z-10 right-5 text-sm text-gray-800 leading-relaxed"
    class:visible
    style="bottom: {CHAT_CLOUD_BOTTOM_OFFSET}px;"
    data-tauri-drag-region
>
    {#if error}
        <Alert.Root variant="destructive">
            <Terminal class="h-4 w-4" />
            <Alert.Title>Error</Alert.Title>
            <Alert.Description>{error}</Alert.Description>
        </Alert.Root>
    {:else}
        <div bind:this={messageContentEl} class="message-content"></div>
    {/if}

    {#if visible}
        <div
            class="transition-overlay"
            transition:slide={{ axis: "y", duration: 300 }}
        ></div>
    {/if}
</div>

<style>
    .chat-cloud {
        opacity: 0;
        visibility: hidden;
        transform: translateY(20px);
        transition:
            opacity 0.3s cubic-bezier(0.4, 0, 0.2, 1),
            transform 0.3s cubic-bezier(0.4, 0, 0.2, 1),
            visibility 0.3s;
    }

    .chat-cloud.visible {
        opacity: 1;
        visibility: visible;
        transform: translateY(0);
    }

    .transition-overlay {
        position: absolute;
        top: 0;
        left: 0;
        right: 0;
        bottom: 0;
        pointer-events: none;
        z-index: -1;
    }

    :global(.message-content h1),
    :global(.message-content h2),
    :global(.message-content h3) {
        margin: 0 0 12px 0;
        color: #1a202c;
        font-weight: 600;
    }

    :global(.message-content code) {
        border-radius: 4px;
    }

    :global(.chat-cloud::-webkit-scrollbar) {
        width: 6px;
    }

    :global(.chat-cloud::-webkit-scrollbar-track) {
        background: transparent;
    }

    :global(.chat-cloud::-webkit-scrollbar-thumb) {
        background: rgba(99, 102, 241, 0.1);
        border-radius: 3px;
    }

    :global(.chat-cloud::-webkit-scrollbar-thumb:hover) {
        background: rgba(99, 102, 241, 0.3);
    }

    :global(.thinking-container) {
        margin-top: 12px;
        border-top: 1px solid #e2e8f0;
        padding-top: 12px;
    }

    :global(.thinking-container details) {
        border: 1px solid #e2e8f0;
        border-radius: 4px;
        background-color: #f7fafc;
    }

    :global(.thinking-container summary) {
        padding: 8px 12px;
        font-weight: 500;
        cursor: pointer;
        outline: none;
        color: #2d3748;
    }

    :global(.thinking-content) {
        padding: 12px;
        border-top: 1px solid #e2e8f0;
        margin-top: 8px;
        white-space: pre-wrap;
        word-wrap: break-word;
        font-family: "SF Mono", Monaco, "Courier New", monospace;
        font-size: 0.85em;
        color: #1a202c;
        max-height: 150px;
        overflow-y: auto;
    }
</style>
