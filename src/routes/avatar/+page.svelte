<script lang="ts">
    import { onMount } from "svelte";
    import { invoke } from "@tauri-apps/api/core";
    import { listen } from "@tauri-apps/api/event";
    import { MessageProcessor } from "$lib/utils/messageProcessor";
    import SendMessage from "$lib/components/avatar/SendMessage.svelte";
    import ChatCloud from "$lib/components/avatar/ChatCloud.svelte";
    import NotificationCircle from "$lib/components/avatar/NotificationCircle.svelte";
    import { Settings } from "lucide-svelte";
    import { fade } from "svelte/transition";
    import { globalConfig } from "$lib/stores/globalConfig.svelte";
    import { takeScreenshot } from "$lib/utils/takeScreenshot";
    import { zeroShotClassifier } from "$lib/services/zeroShotClassification";

    // --- State ---
    let chatCloud = $state<HTMLDivElement | null>(null);
    let avatarContainer = $state<HTMLDivElement | null>(null);
    let customPrompt = $state("");
    let isAnalyzing = $state(false);
    let error = $state("");
    let lastMessage = $state("");
    let isMessageVisible = $state(false);
    let isFocused = $state(false);
    let currentNotification = $state<{
        id: string;
        title: string;
        message: string;
        timestamp: number;
        notification_type: string;
    } | null>(null);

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
        isAnalyzing = true;
        error = "";
        lastMessage = "";

        try {
            await invoke<string>("call_model", {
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

    const handleNotificationAccept = async (id: string) => {
        try {
            await invoke("handle_notification_response", {
                response: {
                    id,
                    action: "accept",
                    timestamp: Date.now(),
                },
            });
            toggleMessage();
        } catch (err) {
            console.error("Failed to handle notification accept:", err);
        }
        currentNotification = null;
    };

    const handleNotificationReject = async (id: string) => {
        try {
            await invoke("handle_notification_response", {
                response: {
                    id,
                    action: "reject",
                    timestamp: Date.now(),
                },
            });
        } catch (err) {
            console.error("Failed to handle notification reject:", err);
        }
        currentNotification = null;
    };

    const handleNotificationOmit = async (id: string) => {
        try {
            await invoke("handle_notification_response", {
                response: {
                    id,
                    action: "omit",
                    timestamp: Date.now(),
                },
            });
        } catch (err) {
            console.error("Failed to handle notification omit:", err);
        }
        currentNotification = null;
    };

    onMount(async () => {
        // Initialize the zero-shot classification worker for this window
        await zeroShotClassifier.initWorker();

        const unlistenChunk = await listen<string>("call-chunk", (event) => {
            if (!isMessageVisible) {
                isMessageVisible = true;
            }
            lastMessage += event.payload;
        });

        const unlistenComplete = await listen("call-complete", async () => {
            isAnalyzing = false;
        });

        const unlistenCancelled = await listen("call-cancelled", async () => {
            isAnalyzing = false;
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

        const unlistenZeroShotClassification = await listen<{
            id: string;
            text: string;
            labels: string[];
        }>("zero-shot-classification", async (event) => {
            const { id, text, labels } = event.payload;
            const result = await zeroShotClassifier.classifySingle(
                text,
                labels,
            );

            await invoke("zero_shot_classification", { id, result });
        });

        const unlistenNotification = await listen<{
            id: string;
            title: string;
            message: string;
            timestamp: number;
            notification_type: string;
        }>("notification", (event) => {
            currentNotification = event.payload;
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

    {#if isFocused}
        <button
            class="absolute bottom-2 right-[80px] w-8 h-8 rounded-full bg-white/90 backdrop-blur-sm border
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

    <!-- Notification Circle -->
    <NotificationCircle
        notification={currentNotification}
        onAccept={handleNotificationAccept}
        onReject={handleNotificationReject}
        onOmit={handleNotificationOmit}
    />

    {#if isMessageVisible}
        <SendMessage
            bind:customPrompt
            {isAnalyzing}
            isStreaming={false}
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
        />
    </div>
</div>
