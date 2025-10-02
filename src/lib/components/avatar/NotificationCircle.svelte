<script lang="ts">
    import { fade, scale } from "svelte/transition";
    import { elasticOut } from "svelte/easing";
    import { Bell, ThumbsUp, ThumbsDown } from "lucide-svelte";

    let TIME_LIMIT = 20;

    let { notification = null, handleNotification } = $props<{
        notification: {
            id: string;
            fromTest: boolean;
        } | null;
        handleNotification: (action: string) => void;
    }>();

    let timeLeft = $state(TIME_LIMIT);
    let isExpanded = $state(false);
    let timeoutId: number | null = null;
    let countdownId: number | null = null;

    $effect(() => {
        if (notification) {
            // Reset state for new notification
            timeLeft = TIME_LIMIT;
            isExpanded = false;

            // Clear any existing timers
            if (timeoutId) clearTimeout(timeoutId);
            if (countdownId) clearInterval(countdownId);

            // Start countdown
            countdownId = setInterval(() => {
                timeLeft--;
                if (timeLeft <= 0) {
                    handleOmit();
                }
            }, 1000);

            // Auto-omit after TIME_LIMIT seconds
            timeoutId = setTimeout(() => {
                handleOmit();
            }, TIME_LIMIT * 1000);
        } else {
            // Clear timers when notification is null
            if (timeoutId) {
                clearTimeout(timeoutId);
                timeoutId = null;
            }
            if (countdownId) {
                clearInterval(countdownId);
                countdownId = null;
            }
        }
    });

    const handleAccept = () => {
        handleNotification("accept");
        cleanup();
    };

    const handleReject = () => {
        handleNotification("reject");
        cleanup();
    };

    const handleOmit = () => {
        handleNotification("omit");
        cleanup();
    };

    const cleanup = () => {
        if (timeoutId) {
            clearTimeout(timeoutId);
            timeoutId = null;
        }
        if (countdownId) {
            clearInterval(countdownId);
            countdownId = null;
        }
    };

    const toggleExpanded = () => {
        isExpanded = !isExpanded;
    };
</script>

{#if notification}
    <div
        class="absolute top-12 -right-8 z-100 w-24 h-24"
        transition:scale={{ duration: 400, easing: elasticOut }}
        role="button"
        tabindex="0"
        onmouseleave={() => (isExpanded = false)}
        onmouseenter={toggleExpanded}
    >
        <!-- Pulsing notification indicator -->
        <div
            class="relative w-10 h-10 bg-yellow-500 rounded-full cursor-pointer shadow-lg"
        >
            <div
                class="absolute inset-0 rounded-sm bg-yellow-400/50 animate-ping"
            ></div>

            <button
                class="w-10 h-10 bg-white/90 rounded-sm border-2 border-yellow-500 flex items-center justify-center text-center"
            >
                <span class="ml-1 text-4xl font-tiny5 font-bold text-yellow-500"
                    >{timeLeft}</span
                >
            </button>
        </div>

        <!-- Expanded notification panel -->
        {#if isExpanded}
            <div
                class="absolute top-8 transform -translate-x-1/2 w-6 rounded-lg shadow-xl"
                transition:fade={{ duration: 200 }}
            >
                <!-- Action buttons -->
                <div class="flex gap-2">
                    <button
                        class="flex-1 flex items-center justify-center gap-1 p-1 bg-green-500 rounded-md hover:bg-green-600 transition-colors text-white"
                        onclick={handleAccept}
                    >
                        <ThumbsUp class="size-6" />
                    </button>

                    <button
                        class="flex-1 flex items-center justify-center gap-1 px-1 bg-red-500 rounded-md hover:bg-red-600 transition-colors text-white"
                        onclick={handleReject}
                    >
                        <ThumbsDown class="size-6" />
                    </button>
                </div>
            </div>
        {/if}
    </div>
{/if}
