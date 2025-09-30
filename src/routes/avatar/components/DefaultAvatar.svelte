<script lang="ts">
    import { onMount } from "svelte";

    const normalEyesURL = "/loyca/normal_eyes.png";
    const halfOpenEyesURL = "/loyca/half-open_eyes.png";
    const closedEyesURL = "/loyca/closed_eyes.png";
    const baseURL = "/loyca/base.png";
    const tiredEyesURL = "/loyca/tired_eyes.png";
    const wideOpenEyesURL = "/loyca/wide-open_eyes.png";
    const openMouthURL = "/loyca/open_beak.png";
    const exclamationMarkURL = "/loyca/exclamation.png";

    let { isStreaming, isNotificationVisible, isCallingModel } = $props<{
        isStreaming: boolean;
        isNotificationVisible: boolean;
        isCallingModel: boolean;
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

    $effect(() => {
        if (isStreaming) {
            talk();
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
        } else {
            baseEyes = normalEyesURL;
            effectURL = normalEyesURL;
        }
    });

    $effect(() => {
        if (isNotificationVisible) {
            effectURL = exclamationMarkURL;
            animateMark();
            baseEyes = wideOpenEyesURL;
            avatarEffectClass = "custom-animate-bounce";
        } else {
            clearTimeout(notifyTimeout);
            baseEyes = normalEyesURL;
            avatarEffectClass = "";
            effectClass = "";
        }
    });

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
            actualEyes = halfOpenEyesURL;
            setTimeout(() => {
                actualEyes = closedEyesURL;
                setTimeout(() => {
                    actualEyes = halfOpenEyesURL;
                    setTimeout(() => {
                        actualEyes = baseEyes;
                        // Schedule next blink after a random delay
                        const randomDelay = Math.random() * 6000 + 2000;
                        blinkTimeout = setTimeout(() => {
                            blink();
                        }, randomDelay);
                    }, 200);
                }, 200);
            }, 200);
        }, 500);
    }

    onMount(() => {
        console.log("DefaultAvatar component mounted");
        blink();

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
        };
    });
</script>

<div class={`relative ${avatarEffectClass}`} data-tauri-drag-region>
    {#if isNotificationVisible || isCallingModel}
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
</style>
