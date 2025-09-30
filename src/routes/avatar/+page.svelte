<script lang="ts">
    import { onMount } from "svelte";
    import { invoke } from "@tauri-apps/api/core";
    import { listen } from "@tauri-apps/api/event";
    import { MessageProcessor } from "$lib/utils/messageProcessor";
    import SendMessage from "$lib/components/avatar/SendMessage.svelte";
    import ChatCloud from "$lib/components/avatar/ChatCloud.svelte";
    import NotificationCircle from "$lib/components/avatar/NotificationCircle.svelte";
    import { Settings, SquarePlus } from "lucide-svelte";
    import { Button } from "$lib/components/ui/button";
    import { globalConfig } from "$lib/stores/globalConfig.svelte";
    import DefaultAvatar from "./components/DefaultAvatar.svelte";
    import { fade } from "svelte/transition";

    // --- State ---
    let chatCloud = $state<HTMLDivElement | null>(null);
    let avatarContainer = $state<HTMLDivElement | null>(null);
    let customPrompt = $state("");
    let error = $state("");
    let lastMessage = $state("");
    let isMessageVisible = $state(false);
    let isFocused = $state(false);
    let isStreaming = $state(false);
    let isCallingModel = $state(false);
    let isNotificationVisible = $state(false);
    let chatSessionId = $state<number | null>(null);
    let currentTool = $state<string>("");
    let currentNotification = $state<{ id: string; fromTest: boolean } | null>(
        null,
    );

    // --- Constants ---
    const AVATAR_SIZE = 80;
    const WINDOW_PADDING = 40;
    const GAP = 8;
    const DEFAULT_WINDOW_SIZE = {
        width: AVATAR_SIZE + WINDOW_PADDING * 2,
        height: AVATAR_SIZE + WINDOW_PADDING * 2,
    };

    const updateWindowSize = () => {
        let newWidth: number, newHeight: number;

        if (isMessageVisible && chatCloud) {
            const cloudElement = chatCloud.firstElementChild;
            if (cloudElement) {
                const maxWidth = 600; // Match the max-w-[600px] from ChatCloud
                const maxHeight = 600; // Match the max-h-[600px] from ChatCloud

                const actualWidth = Math.min(
                    cloudElement.scrollWidth || cloudElement.clientWidth,
                    maxWidth,
                );
                const actualHeight = Math.min(
                    cloudElement.scrollHeight || cloudElement.clientHeight,
                    maxHeight,
                );

                // Ensure minimum width is respected
                newWidth = Math.max(actualWidth, 390) + WINDOW_PADDING * 2; // 390px is min-w
                newHeight =
                    actualHeight + AVATAR_SIZE + GAP + WINDOW_PADDING * 2;
            } else {
                // Fallback if the element isn't there
                newWidth = DEFAULT_WINDOW_SIZE.width;
                newHeight = DEFAULT_WINDOW_SIZE.height;
            }
        } else {
            newWidth = DEFAULT_WINDOW_SIZE.width;
            newHeight = DEFAULT_WINDOW_SIZE.height;
        }

        invoke("resize_avatar_window", {
            width: newWidth,
            height: newHeight,
        });
    };

    $effect(() => {
        isMessageVisible;
        // Add a small delay to ensure content is rendered before measuring
        setTimeout(() => {
            updateWindowSize();
        }, 50);
    });

    const showMessage = (message: string) => {
        lastMessage = message;
        isMessageVisible = true;
        // Update window size after content is likely rendered
        setTimeout(() => {
            updateWindowSize();
        }, 100);
    };

    const hideMessage = () => {
        if (!isMessageVisible) return;
        isMessageVisible = false;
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

    async function callModel(stream: boolean) {
        isCallingModel = true;
        error = "";
        lastMessage = "";

        try {
            chatSessionId = await invoke<number>("call_model", {
                prompt: customPrompt.trim() || "Tell me a joke",
                stream,
                sessionId: chatSessionId,
            });
        } catch (err) {
            error = `Analysis failed: ${err}`;
        } finally {
            isCallingModel = false;
        }
    }

    async function stopModel() {
        try {
            await invoke("stop_model");
        } catch (err) {
            console.error("Failed to stop model:", err);
            error = `Failed to stop model: ${err}`;
        }
    }

    async function openConfigWindow() {
        try {
            await invoke("create_main_window");
        } catch (err) {
            console.error("Failed to open config window:", err);
            error = `Failed to open config: ${err}`;
        }
    }

    async function newChat() {
        chatSessionId = null;
        showMessage("*Waiting for user input*...");
    }

    const handleNotification = async (action: string) => {
        try {
            if (!currentNotification) return;

            const { id, fromTest } = currentNotification;
            currentNotification = null;
            isNotificationVisible = false;

            await invoke("handle_notification_response", {
                response: {
                    id,
                    action,
                    timestamp: Date.now(),
                    from_test: fromTest,
                },
            });
            if (action === "accept") {
                lastMessage = "...";
                toggleMessage();
            }
        } catch (err) {
            console.error("Failed to handle notification accept:", err);
        }
    };

    onMount(async () => {
        const unlistenChunk = await listen<string>("call-chunk", (event) => {
            if (!isMessageVisible) {
                isMessageVisible = true;
            }
            isCallingModel = false;
            isStreaming = true;
            lastMessage += event.payload;
        });

        const unlistenToolCall = await listen<string>("tool-call", (event) => {
            currentTool = event.payload;
        });

        const unlistenComplete = await listen("call-complete", async () => {
            isStreaming = false;
        });

        const unlistenCancelled = await listen("call-cancelled", async () => {
            isStreaming = false;
            if (lastMessage) {
                lastMessage += "\n\n*... Model stopped by user*";
            } else {
                lastMessage = "*Model stopped by user*";
                isMessageVisible = true;
            }
        });

        // const resp = await invoke("start_intention_analysis_command");

        const unlistenSetConfigValue = await listen(
            "set-config-value",
            async () => {
                await globalConfig.loadConfig();
            },
        );

        const unlistenNotification = await listen<{
            id: string;
            from_test: boolean;
        }>("notification", (event) => {
            currentNotification = {
                id: event.payload.id,
                fromTest: event.payload.from_test,
            };
            isNotificationVisible = true;
        });

        // Start notification service
        try {
            await invoke("start_notification_service");
        } catch (err) {
            console.error("Failed to start notification service:", err);
        }

        const demoMessage = MessageProcessor.createDemoMessage();
        showMessage(demoMessage);

        if (globalConfig.enable_background_tasks) {
            await invoke("init_background_task_manager");
        }
    });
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
        class="absolute -bottom-4 -right-2 scale-[75%] overflow-hidden transition-all duration-300 ease-out z-2"
        onclick={toggleMessage}
        role="button"
        tabindex="0"
        onkeydown={(e) => e.key === "Enter" && toggleMessage()}
        data-tauri-drag-region
    >
        <DefaultAvatar
            {isStreaming}
            {isNotificationVisible}
            {isCallingModel}
            {isFocused}
        />
    </div>
    <!-- {#if currentNotification}
        <div
            class="absolute bottom-7.5 right-7.5 w-[60px] h-[60px] rounded-full bg-yellow-400 animate-ping z-1 [animation-duration:_1.5s]"
        ></div>
    {/if} -->

    {#if isFocused}
        <div
            transition:fade
            class={`absolute bottom-2 ${isMessageVisible ? "right-[110px]" : "translate-x-[30px]"} z-30 transition delay-150 duration-300 ease-in-out `}
        >
            {#if isMessageVisible}
                <Button
                    class="h-8 w-26 px-2"
                    size="none"
                    variant="secondary"
                    onclick={newChat}
                    title="New Chat"
                >
                    <SquarePlus class="w-5 h-5" />
                    New Chat
                </Button>
            {/if}
            <Button
                class=""
                variant="secondary"
                size="icon"
                onclick={openConfigWindow}
                title="Open Configuration"
            >
                <Settings class="w-8 h-8" />
            </Button>
        </div>
    {/if}

    <!-- Notification Circle -->
    <NotificationCircle
        notification={currentNotification}
        {handleNotification}
    />

    {#if isMessageVisible && isFocused}
        <SendMessage
            bind:customPrompt
            {isStreaming}
            onSend={() => callModel(true)}
            onStop={stopModel}
        />
    {/if}

    <div bind:this={chatCloud}>
        <ChatCloud
            message={lastMessage}
            {error}
            visible={isMessageVisible}
            onContentChanged={updateWindowSize}
            {currentTool}
        />
    </div>
</div>
