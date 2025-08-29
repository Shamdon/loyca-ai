<script lang="ts">
    import { onMount } from "svelte";
    import { invoke } from "@tauri-apps/api/core";
    import { listen } from "@tauri-apps/api/event";
    import { openUrl } from "@tauri-apps/plugin-opener";
    import hljs from "highlight.js";
    import { Marked } from "marked";
    import { markedHighlight } from "marked-highlight";

    // State variables using Svelte 5 runes
    let chatCloud = $state<HTMLDivElement | null>(null);
    let messageContent = $state<HTMLDivElement | null>(null);
    let messageTimestamp = $state<HTMLDivElement | null>(null);
    let avatarContainer = $state<HTMLDivElement | null>(null);

    let lastMessage = $state<{ message: string; timestamp: number } | null>(
        null,
    );
    let isMessageVisible = $state(false);

    // Constants for sizing
    const AVATAR_HEIGHT = 80;
    const PADDING = 100;
    const DEFAULT_WINDOW_SIZE = { width: 120, height: 120 };

    // Import marked and highlight.js dynamically
    let marked: any = null;

    const updateWindowSize = () => {
        requestAnimationFrame(() => {
            let newWidth: number, newHeight: number;

            if (isMessageVisible && chatCloud) {
                const cloudRect = chatCloud.getBoundingClientRect();
                newWidth = cloudRect.width + PADDING;
                newHeight = cloudRect.height + AVATAR_HEIGHT + PADDING;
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

    const showMessage = (message: string, timestamp: number) => {
        lastMessage = { message, timestamp };

        let processedMessage = message;

        const thinkTagStart = processedMessage.indexOf("<think>");
        const thinkTagEnd = processedMessage.indexOf("</think>");

        if (thinkTagStart !== -1) {
            const beforeThink = processedMessage.substring(0, thinkTagStart);
            let afterThink = "";
            let thinkContent = "";

            if (thinkTagEnd > thinkTagStart) {
                thinkContent = processedMessage.substring(
                    thinkTagStart + "<think>".length,
                    thinkTagEnd,
                );
                afterThink = processedMessage.substring(
                    thinkTagEnd + "</think>".length,
                );
            } else {
                thinkContent = processedMessage.substring(
                    thinkTagStart + "<think>".length,
                );
            }

            const sanitizedThinkContent = thinkContent
                .replace(/&/g, "&amp;")
                .replace(/</g, "&lt;")
                .replace(/>/g, "&gt;");

            const thinkHtml = `<div class="thinking-container">
				<details>
					<summary>💡 Thinking...</summary>
					<div class="thinking-content">${sanitizedThinkContent.trim()}</div>
				</details>
			</div>`;

            processedMessage =
                beforeThink + "\n\n" + thinkHtml + "\n\n" + afterThink;
        }

        if (messageContent && marked) {
            messageContent.innerHTML = marked.parse(processedMessage);

            // Handle external links
            const links = messageContent.querySelectorAll("a[href]");
            links.forEach((link) => {
                link.addEventListener("click", (e) => {
                    e.preventDefault();
                    const href = link.getAttribute("href");
                    if (
                        href &&
                        (href.startsWith("http://") ||
                            href.startsWith("https://"))
                    ) {
                        openUrl(href);
                    }
                });
            });
        }

        if (messageTimestamp) {
            messageTimestamp.textContent = new Date(
                timestamp,
            ).toLocaleTimeString([], {
                hour: "2-digit",
                minute: "2-digit",
            });
        }

        if (chatCloud) {
            chatCloud.classList.remove("hide");
            chatCloud.classList.add("show");
        }
        isMessageVisible = true;
        updateWindowSize();
    };

    const hideMessage = () => {
        if (!isMessageVisible) return;
        if (chatCloud) {
            chatCloud.classList.add("hide");
        }
        isMessageVisible = false;
        updateWindowSize();
    };

    const toggleMessage = () => {
        if (isMessageVisible) {
            hideMessage();
        } else if (lastMessage) {
            showMessage(lastMessage.message, lastMessage.timestamp);
        }
    };

    const handleKeydown = (e: KeyboardEvent) => {
        if (e.key === "Escape") hideMessage();
    };

    onMount(() => {
        let unlisten: (() => void) | undefined;

        // Load marked and highlight.js
        const initializeComponents = async () => {
            try {
                marked = new Marked(
                    markedHighlight({
                        emptyLangClass: "hljs",
                        langPrefix: "hljs language-",
                        highlight(code: string, lang: string) {
                            const language = hljs.getLanguage(lang)
                                ? lang
                                : "plaintext";
                            return hljs.highlight(code, { language }).value;
                        },
                    }),
                );

                // Listen for chat messages
                unlisten = await listen("chat-message", (event: any) => {
                    const { message, timestamp } = event.payload;
                    showMessage(message, timestamp);
                });

                // Demo message
                const demoMessage = `# Welcome! 👋

Click my avatar to hide or show \`this\` message.

<think>
Here's a breakdown of the plan:
1. Greet the user.
2. Explain how to use the interface.
3. Provide a code example.
4. Show off the new "thinking" feature.
</think>
You can find a link [here](https://tauri.app).

\`\`\`python
for i in range(10):
    print(i)
\`\`\`
`;

                showMessage(demoMessage, Date.now());
            } catch (error) {
                console.error("Failed to load dependencies:", error);
            }
        };

        initializeComponents();

        // Cleanup
        return () => {
            if (unlisten) {
                unlisten();
            }
        };
    });

    $effect(() => {
        console.log("Effect triggered");
        $inspect(messageContent);
    });
</script>

<svelte:window onkeydown={handleKeydown} />

<svelte:head>
    <link
        rel="stylesheet"
        href="https://cdnjs.cloudflare.com/ajax/libs/highlight.js/11.11.1/styles/github.min.css"
    />
</svelte:head>

<div
    class="w-screen h-screen bg-transparent overflow-hidden cursor-grab select-none relative font-sans active:cursor-grabbing"
    data-tauri-drag-region
>
    <div
        bind:this={avatarContainer}
        class="absolute bottom-5 left-1/2 transform -translate-x-1/2 w-[70px] h-[70px] rounded-full overflow-hidden transition-all duration-300 ease-out bg-gradient-to-br from-indigo-400 to-purple-500 hover:-translate-y-0.5 active:translate-y-0"
        onclick={toggleMessage}
        role="button"
        tabindex="0"
        onkeydown={(e) => e.key === "Enter" && toggleMessage()}
        data-tauri-drag-region
    >
        <img
            src="https://i.pravatar.cc/70"
            alt="AI Assistant Avatar"
            class="w-full h-full object-cover pointer-events-none rounded-full"
        />
    </div>

    <div
        bind:this={chatCloud}
        class="chat-cloud fixed bg-white/95 backdrop-blur-xl rounded border border-black/10 p-5 overflow-y-auto min-w-[280px] max-w-[450px] max-h-60 invisible opacity-0 z-[1000] bottom-[110px] left-1/2 transformtext-sm text-gray-700 leading-relaxed"
        data-tauri-drag-region
    >
        <div bind:this={messageContent} class="message-content"></div>
        <div
            bind:this={messageTimestamp}
            class="message-timestamp text-xs text-gray-400 mt-3 text-right"
        ></div>
    </div>
</div>

<style>
    :global(.chat-cloud.show) {
        visibility: visible;
        opacity: 1;
        animation: slideInUp 0.4s cubic-bezier(0.4, 0, 0.2, 1) forwards;
    }

    :global(.chat-cloud.hide) {
        animation: slideOutUp 0.3s cubic-bezier(0.4, 0, 0.2, 1) forwards;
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

    @keyframes slideInUp {
        from {
            opacity: 0;
            transform: translateX(-50%) translateY(20px) scale(0.95);
        }
        to {
            opacity: 1;
            transform: translateX(-50%) translateY(0) scale(1);
        }
    }

    @keyframes slideOutUp {
        from {
            opacity: 1;
            transform: translateX(-50%) translateY(0) scale(1);
        }
        to {
            opacity: 0;
            visibility: hidden;
            transform: translateX(-50%) translateY(20px) scale(0.95);
        }
    }
</style>
