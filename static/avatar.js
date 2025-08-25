document.addEventListener("DOMContentLoaded", () => {
  if (!window.__TAURI__) {
    console.error("Tauri API not found.");
    return;
  }

  const { invoke } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;
  const { openUrl } = window.__TAURI__.opener;

  // --- Cache DOM elements ---
  const chatCloud = document.getElementById("chatCloud");
  const messageContent = document.getElementById("messageContent");
  const messageTimestamp = document.getElementById("messageTimestamp");
  const avatarContainer = document.querySelector(".avatar-container");

  // --- Constants for sizing ---
  const AVATAR_HEIGHT = 80; // The height of your avatar
  const PADDING = 40; // Extra padding around the chat cloud
  const DEFAULT_WINDOW_SIZE = { width: 120, height: 120 };

  // --- State management ---
  let lastMessage = null;
  let isMessageVisible = false;

  const { Marked } = globalThis.marked;
  const { markedHighlight } = globalThis.markedHighlight;
  const marked = new Marked(
    markedHighlight({
      emptyLangClass: "hljs",
      langPrefix: "hljs language-",
      highlight(code, lang, info) {
        const language = globalThis.hljs.getLanguage(lang) ? lang : "plaintext";
        return hljs.highlight(code, { language }).value;
      },
    }),
  );

  const updateWindowSize = () => {
    // Use requestAnimationFrame to ensure the DOM is painted before we measure it
    requestAnimationFrame(() => {
      let newWidth, newHeight;

      if (isMessageVisible) {
        // Calculate size based on the cloud's rendered dimensions
        const cloudRect = chatCloud.getBoundingClientRect();
        newWidth = cloudRect.width + PADDING;
        // Total height is the cloud, the avatar, and the gap between them
        newHeight = cloudRect.height + AVATAR_HEIGHT + PADDING;
      } else {
        // When hidden, shrink to default size
        newWidth = DEFAULT_WINDOW_SIZE.width;
        newHeight = DEFAULT_WINDOW_SIZE.height;
      }

      // Call the Rust command to resize the window
      invoke("resize_avatar_window", { width: newWidth, height: newHeight });
    });
  };

  const showMessage = (message, timestamp) => {
    lastMessage = { message, timestamp };

    let processedMessage = message;

    const thinkTagStart = processedMessage.indexOf("<think>");
    const thinkTagEnd = processedMessage.indexOf("</think>");

    if (thinkTagStart !== -1) {
      const beforeThink = processedMessage.substring(0, thinkTagStart);
      let afterThink = "";
      let thinkContent = "";

      if (thinkTagEnd > thinkTagStart) {
        // Tag is closed
        thinkContent = processedMessage.substring(
          thinkTagStart + "<think>".length,
          thinkTagEnd,
        );
        afterThink = processedMessage.substring(
          thinkTagEnd + "</think>".length,
        );
      } else {
        // Tag is open but not yet closed
        thinkContent = processedMessage.substring(
          thinkTagStart + "<think>".length,
        );
      }

      // Simple sanitization for the content inside <think>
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

      processedMessage = beforeThink + "\n\n" + thinkHtml + "\n\n" + afterThink;
    }

    messageContent.innerHTML = marked.parse(processedMessage);

    messageTimestamp.textContent = new Date(timestamp).toLocaleTimeString([], {
      hour: "2-digit",
      minute: "2-digit",
    });

    // Handle external links to open in browser
    const links = messageContent.querySelectorAll("a[href]");
    links.forEach((link) => {
      link.addEventListener("click", (e) => {
        e.preventDefault();
        const href = link.getAttribute("href");
        if (
          href &&
          (href.startsWith("http://") || href.startsWith("https://"))
        ) {
          openUrl(href);
        }
      });
    });

    chatCloud.classList.remove("hide");
    chatCloud.classList.add("show");
    isMessageVisible = true;

    updateWindowSize();
  };

  const hideMessage = () => {
    if (!isMessageVisible) return;
    chatCloud.classList.add("hide");
    isMessageVisible = false;

    // ✨ Call the resize function after hiding a message
    updateWindowSize();
  };

  const toggleMessage = () => {
    if (isMessageVisible) {
      hideMessage();
    } else if (lastMessage) {
      showMessage(lastMessage.message, lastMessage.timestamp);
    }
  };

  // --- Event Listeners ---
  listen("chat-message", (event) => {
    const { message, timestamp } = event.payload;
    showMessage(message, timestamp);
  });

  avatarContainer.addEventListener("click", toggleMessage);
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") hideMessage();
  });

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
});
