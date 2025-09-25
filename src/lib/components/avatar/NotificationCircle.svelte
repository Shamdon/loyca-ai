<script lang="ts">
    import { fade, scale } from "svelte/transition";
    import { elasticOut } from "svelte/easing";
    import { Bell, ThumbsUp, ThumbsDown } from "lucide-svelte";

    let {
        notificationId = null,
        onAccept,
        onReject,
        onOmit,
    } = $props<{
        notificationId: string | null;
        onAccept: (id: string) => void;
        onReject: (id: string) => void;
        onOmit: (id: string) => void;
    }>();

    let timeLeft = $state(10);
    let isExpanded = $state(false);
    let timeoutId: number | null = null;
    let countdownId: number | null = null;

    $effect(() => {
        if (notificationId) {
            // Reset state for new notification
            timeLeft = 10;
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

            // Auto-omit after 10 seconds
            timeoutId = setTimeout(() => {
                handleOmit();
            }, 10000);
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
        if (notificationId) {
            onAccept(notificationId);
            cleanup();
        }
    };

    const handleReject = () => {
        if (notificationId) {
            onReject(notificationId);
            cleanup();
        }
    };

    const handleOmit = () => {
        if (notificationId) {
            onOmit(notificationId);
            cleanup();
        }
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

{#if notificationId}
    <div
        class="absolute bottom-4 right-5 z-100"
        transition:scale={{ duration: 400, easing: elasticOut }}
        role="button"
        tabindex="0"
        onmouseleave={() => (isExpanded = false)}
        onmouseenter={toggleExpanded}
    >
        <!-- Pulsing notification indicator -->
        <div
            class="relative w-6 h-6 bg-yellow-500 rounded-full cursor-pointer shadow-lg"
        >
            <div
                class="absolute inset-0 rounded-full bg-yellow-400 animate-ping opacity-75"
            ></div>

            <div class="absolute inset-0 flex items-center justify-center">
                <Bell class="w-3 h-3 text-white" />
            </div>
            <div
                class="absolute -bottom-1 -right-1 w-4 h-4 bg-white rounded-full border-2 border-yellow-500 flex items-center justify-center"
            >
                <span class="text-xs font-bold text-yellow-500">{timeLeft}</span
                >
            </div>
        </div>

        <!-- Expanded notification panel -->
        {#if isExpanded}
            <div
                class="absolute -top-6 transform -translate-x-1/2 w-6 rounded-lg shadow-xl"
                transition:fade={{ duration: 200 }}
            >
                <!-- Action buttons -->
                <div class="flex gap-1">
                    <button
                        class="flex-1 flex items-center justify-center gap-1 p-1 bg-green-500 rounded-md hover:bg-green-600 transition-colors text-white"
                        onclick={handleAccept}
                    >
                        <ThumbsUp class="w-4 h-4" />
                    </button>

                    <button
                        class="flex-1 flex items-center justify-center gap-1 px-1 bg-red-500 rounded-md hover:bg-red-600 transition-colors text-white"
                        onclick={handleReject}
                    >
                        <ThumbsDown class="w-4 h-4" />
                    </button>
                </div>
            </div>
        {/if}
    </div>
{/if}
