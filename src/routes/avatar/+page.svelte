<script lang="ts">
    import { onMount } from "svelte";
    import { invoke } from "@tauri-apps/api/core";
    import { listen } from "@tauri-apps/api/event";
    import {
        messageProcessor,
        MessageProcessor,
    } from "$lib/utils/messageProcessor";
    import * as Alert from "$lib/components/ui/alert";
    import SendMessage from "$lib/components/avatar/SendMessage.svelte";
    import { Terminal, Settings } from "lucide-svelte";
    import { fade, slide } from "svelte/transition";

    let chatCloud = $state<HTMLDivElement | null>(null);
    let messageContent = $state<HTMLDivElement | null>(null);
    let avatarContainer = $state<HTMLDivElement | null>(null);
    let customPrompt = $state("");
    let isAnalyzing = $state(false);
    let error = $state("");

    let lastMessage = $state("");
    let isMessageVisible = $state(false);
    let isFocused = $state(false);

    const AVATAR_SIZE = 80;
    const WINDOW_PADDING = 20; // Padding from the edge of the window to the content
    const GAP = 8; // Gap between avatar and chat cloud
    const DEFAULT_WINDOW_SIZE = {
        width: AVATAR_SIZE + WINDOW_PADDING * 2,
        height: AVATAR_SIZE + WINDOW_PADDING * 2,
    };
    const CHAT_CLOUD_BOTTOM_OFFSET = AVATAR_SIZE + WINDOW_PADDING + GAP;

    // --- Logic for updating window size (REFACTORED) ---
    const updateWindowSize = () => {
        requestAnimationFrame(() => {
            let newWidth: number, newHeight: number;

            if (isMessageVisible && chatCloud) {
                const cloudRect = chatCloud.getBoundingClientRect();
                newWidth = cloudRect.width + WINDOW_PADDING * 2;
                newHeight =
                    cloudRect.height + AVATAR_SIZE + GAP + WINDOW_PADDING * 2;
            } else {
                newWidth = DEFAULT_WINDOW_SIZE.width;
                newHeight = DEFAULT_WINDOW_SIZE.height;
            }

            invoke("resize_avatar_window", {
                width: newWidth,
                height: newHeight,
            });
        });
    };

    const showMessage = (message: string) => {
        lastMessage = message;

        if (messageContent) {
            messageProcessor.renderToElement(message, messageContent);
        }

        isMessageVisible = true;
        updateWindowSize();
    };

    const hideMessage = () => {
        if (!isMessageVisible) return;
        isMessageVisible = false;
        updateWindowSize();
    };

    const toggleMessage = () => {
        if (isMessageVisible) {
            hideMessage();
        } else if (lastMessage || error) {
            showMessage(lastMessage);
        }
    };

    const handleKeydown = (e: KeyboardEvent) => {
        if (e.key === "Escape") hideMessage();
    };

    // Core Functions
    async function callModel(stream: boolean) {
        isAnalyzing = true;
        error = "";
        lastMessage = "";

        try {
            const result = await invoke<string>("call_model", {
                prompt: customPrompt.trim() || "Tell me a joke",
                stream,
            });
        } catch (err) {
            error = `Analysis failed: ${err}`;
        } finally {
            isAnalyzing = false;
        }
    }

    async function stopModel() {
        // await invoke("stop_model");
    }

    async function openConfigWindow() {
        try {
            await invoke("create_main_window");
        } catch (error) {
            console.error("Failed to open config window:", error);
            error = `Failed to open config: ${error}`;
        }
    }

    onMount(async () => {
        const unlistenChunk = await listen<string>("call-chunk", (event) => {
            lastMessage += event.payload;
            showMessage(lastMessage);
        });

        const unlistenComplete = await listen("call-complete", async () => {
            isAnalyzing = false;
        });

        // Show demo message
        const demoMessage = MessageProcessor.createDemoMessage();
        showMessage(demoMessage);

        // return () => {
        //     if (unlisten) {
        //         unlisten();
        //     }
        // };
    });

    // $effect(() => {
    //     if (error) {
    //         updateWindowSize();
    //     }
    // });
</script>

<svelte:window
    onkeydown={handleKeydown}
    onfocus={() => (isFocused = true)}
    onblur={() => (isFocused = false)}
/>

<svelte:head>
    <link
        rel="stylesheet"
        href="https://cdnjs.cloudflare.com/ajax/libs/highlight.js/11.11.1/styles/github.min.css"
    />
</svelte:head>

<div
    class="w-screen h-screen bg-transparent overflow-hidden cursor-grab select-none relative font-sans active:cursor-grabbing p-5"
    data-tauri-drag-region
>
    <div
        bind:this={avatarContainer}
        class="absolute bottom-5 right-5 w-[80px] h-[80px] rounded-full overflow-hidden transition-all duration-300 ease-out bg-gradient-to-br from-indigo-400 to-purple-500"
        onclick={toggleMessage}
        role="button"
        tabindex="0"
        onkeydown={(e) => e.key === "Enter" && toggleMessage()}
        data-tauri-drag-region
    >
        <img
            src="https://i.pravatar.cc/80"
            alt="AI Assistant Avatar"
            class="w-full h-full object-cover pointer-events-none rounded-full"
        />
    </div>

    <!-- Config Button -->
    {#if isFocused}
        <button
            class="absolute bottom-5 right-[80px] w-8 h-8 rounded-full bg-white/90 backdrop-blur-sm border
            border-black/10 shadow-lg hover:bg-white hover:shadow-xl transition-all duration-200
            flex items-center justify-center text-gray-600 hover:text-indigo-600"
            onclick={openConfigWindow}
            title="Open Configuration"
            type="button"
            transition:fade
        >
            <Settings class="w-4 h-4" />
        </button>
    {/if}

    {#if isMessageVisible}
        <div
            class="absolute bottom-12 right-[110px] w-[300px]"
            transition:slide={{ axis: "x" }}
        >
            <SendMessage
                bind:customPrompt
                {isAnalyzing}
                isStreaming={false}
                onSend={() => callModel(true)}
                onStop={stopModel}
            />
        </div>
    {/if}

    <div
        bind:this={chatCloud}
        class="chat-cloud absolute bg-white/95 backdrop-blur-xl rounded border border-black/10 p-5 overflow-y-auto min-w-[400px] max-w-[600px] max-h-[600px] z-[1000] right-5 text-sm text-gray-700 leading-relaxed"
        class:visible={isMessageVisible}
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
            <div bind:this={messageContent} class="message-content"></div>
        {/if}

        {#if isMessageVisible}
            <div
                class="transition-overlay"
                transition:slide={{ axis: "y", duration: 300 }}
            ></div>
        {/if}
    </div>
</div>

<style>
    .chat-cloud {
        opacity: 0;
        visibility: hidden;
        transform: translateY(20px);
        transition: all 0.3s cubic-bezier(0.4, 0, 0.2, 1);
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
