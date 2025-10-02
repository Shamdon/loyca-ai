<script lang="ts">
    import NotificationCircle from "$lib/components/avatar/NotificationCircle.svelte";
    import { onMount } from "svelte";

    const normalEyesURL = "/loyca/normal_eyes.png";
    const halfOpenEyesURL = "/loyca/half-open_eyes.png";
    const closedEyesURL = "/loyca/closed_eyes.png";
    const baseURL = "/loyca/base.png";
    const tiredEyesURL = "/loyca/tired_eyes.png";
    const wideOpenEyesURL = "/loyca/wide-open_eyes.png";
    const openMouthURL = "/loyca/open_beak.png";
    const exclamationMarkURL = "/loyca/exclamation.png";
    const sleepyURL = "/loyca/sleepy.png";

    let {
        isStreaming,
        isCallingModel,
        isFocused,
        notification,
        handleNotification,
    } = $props<{
        isStreaming: boolean;
        isCallingModel: boolean;
        isFocused: boolean;
        notification: {
            id: string;
            fromTest: boolean;
        } | null;
        handleNotification: (action: string) => void;
    }>();

    let baseEyes = $state(normalEyesURL);
    let actualEyes = $state(normalEyesURL);
    let actualAvatar = $state(baseURL);

    let effectURL = $state(exclamationMarkURL);
    let effectClass = $state("");
    let avatarEffectClass = $state("");

    let blinkTimeout: ReturnType<typeof setTimeout>;
    let talkTimeout: ReturnType<typeof setTimeout>;
    let talkMouthTimeout: ReturnType<typeof setTimeout>;
    let notifyTimeout: ReturnType<typeof setTimeout>;
    let sleepyTimeout: ReturnType<typeof setTimeout>;

    let isSleepy = $state(false);

    const tiredAfter = 120000; // Milliseconds

    $effect(() => {
        if (isStreaming) {
            talk();
            resetSleepyTimer();
        } else {
            clearTimeout(talkTimeout);
            clearTimeout(talkMouthTimeout);
            actualAvatar = baseURL;
        }
    });

    $effect(() => {
        if (isCallingModel) {
            clearTimeout(blinkTimeout);
            baseEyes = halfOpenEyesURL;
            effectURL = exclamationMarkURL;
            blink();
            resetSleepyTimer();
        } else {
            baseEyes = normalEyesURL;
            effectURL = normalEyesURL;
        }
    });

    $effect(() => {
        if (notification) {
            effectURL = exclamationMarkURL;
            animateMark();
            baseEyes = wideOpenEyesURL;
            actualEyes = wideOpenEyesURL;
            avatarEffectClass = "custom-animate-bounce";
            resetSleepyTimer();
        } else {
            clearTimeout(notifyTimeout);
            baseEyes = normalEyesURL;
            avatarEffectClass = "";
            effectClass = "";
        }
    });

    // Sleepy timer effect
    $effect(() => {
        if (
            !isStreaming &&
            !notification &&
            !isCallingModel &&
            !isFocused &&
            !isSleepy
        ) {
            startSleepyTimer();
        } else if (
            isSleepy &&
            (isStreaming || notification || isCallingModel || isFocused)
        ) {
            isSleepy = false;
            clearTimeout(sleepyTimeout);
            if (isFocused) {
                baseEyes = halfOpenEyesURL;
            } else {
                baseEyes = normalEyesURL;
            }
        }
    });

    function startSleepyTimer() {
        clearTimeout(sleepyTimeout);

        sleepyTimeout = setTimeout(() => {
            if (
                !isStreaming &&
                !notification &&
                !isCallingModel &&
                !isFocused
            ) {
                baseEyes = halfOpenEyesURL;
                actualEyes = halfOpenEyesURL;
                setTimeout(() => {
                    isSleepy = true;
                    baseEyes = tiredEyesURL;
                    actualEyes = tiredEyesURL;
                    effectURL = sleepyURL;
                    effectClass = "custom-animate-ping";
                    avatarEffectClass = "custom-animate";
                }, tiredAfter / 2);
            }
        }, tiredAfter);
    }

    function resetSleepyTimer() {
        if (isSleepy) {
            isSleepy = false;
            if (isFocused) {
                baseEyes = halfOpenEyesURL;
            } else {
                baseEyes = normalEyesURL;
            }
            if (!isCallingModel) {
                effectURL = normalEyesURL;
                effectClass = "";
            }
        }
        clearTimeout(sleepyTimeout);

        if (!isStreaming && !notification && !isCallingModel && !isFocused) {
            startSleepyTimer();
        }
    }

    function animateMark() {
        effectURL = exclamationMarkURL;
        effectClass = "rotate-6";
        setTimeout(() => {
            effectClass = "-rotate-6";
            notifyTimeout = setTimeout(() => {
                animateMark();
            }, 500);
        }, 500);
    }

    function talk() {
        actualAvatar = openMouthURL;
        talkMouthTimeout = setTimeout(() => {
            actualAvatar = baseURL;
            const randomDelay = Math.random() * 100 + 200;
            talkTimeout = setTimeout(() => {
                talk();
            }, randomDelay);
        }, 200);
    }

    function blink() {
        actualEyes = baseEyes;
        setTimeout(() => {
            actualEyes = isSleepy ? tiredEyesURL : halfOpenEyesURL;
            setTimeout(() => {
                actualEyes = closedEyesURL;
                setTimeout(
                    () => {
                        actualEyes = isSleepy ? tiredEyesURL : halfOpenEyesURL;
                        setTimeout(() => {
                            actualEyes = baseEyes;
                            // Schedule next blink after a random delay
                            const randomDelay = Math.random() * 6000 + 2000;
                            blinkTimeout = setTimeout(() => {
                                blink();
                            }, randomDelay);
                        }, 200);
                    },
                    isSleepy ? Math.random() * 6000 + 2000 : 200,
                );
            }, 200);
        }, 500);
    }

    onMount(() => {
        blink();
        startSleepyTimer();

        return () => {
            if (blinkTimeout) {
                clearTimeout(blinkTimeout);
            }
            if (talkTimeout) {
                clearTimeout(talkTimeout);
            }
            if (talkMouthTimeout) {
                clearTimeout(talkMouthTimeout);
            }
            if (sleepyTimeout) {
                clearTimeout(sleepyTimeout);
            }
        };
    });
</script>

<div>
    <div class={`relative ${avatarEffectClass}`} data-tauri-drag-region>
        {#if notification || isCallingModel || isSleepy}
            <img
                src={effectURL}
                class={`absolute pointer-events-none ${effectClass}`}
                alt=""
            />
        {/if}
        <div data-tauri-drag-region>
            <img src={actualEyes} class="absolute pointer-events-none" alt="" />
            <img
                src={actualAvatar}
                alt="AI Assistant Avatar"
                class="pointer-events-none z-2"
            />
        </div>
    </div>
    <!-- Notification Circle -->
    <NotificationCircle {notification} {handleNotification} />
</div>

<style>
    .custom-animate-bounce {
        animation: bounce 1s infinite;
    }

    @keyframes bounce {
        0%,
        20%,
        50%,
        80%,
        100% {
            transform: translateY(0);
        }
        40% {
            transform: translateY(-10px);
        }
        60% {
            transform: translateY(-5px);
        }
    }

    .custom-animate-ping {
        animation: ping 3s infinite;
    }

    @keyframes ping {
        0% {
            transform: scale(0.9);
        }
        75% {
            transform: scale(1);
        }
        100% {
            transform: scale(0.9);
        }
    }

    .custom-animate-expand {
        animation: expand 3s infinite;
    }

    @keyframes expand {
        0% {
            transform: scale(0.95);
        }
        50% {
            transform: scale(1);
        }
        100% {
            transform: scale(0.95);
        }
    }
</style>
