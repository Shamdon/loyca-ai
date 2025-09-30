import hljs from "highlight.js";
import { Marked } from "marked";
import { markedHighlight } from "marked-highlight";
import { openUrl } from "@tauri-apps/plugin-opener";

export interface ProcessedMessage {
  html: string;
  hasThinking: boolean;
}

export class MessageProcessor {
  private marked: Marked;

  constructor() {
    this.marked = new Marked(
      markedHighlight({
        emptyLangClass: "hljs",
        langPrefix: "hljs language-",
        highlight(code: string, lang: string) {
          const language = hljs.getLanguage(lang) ? lang : "plaintext";
          return hljs.highlight(code, { language }).value;
        },
      }),
    );

    // Configure marked to handle line breaks
    this.marked.setOptions({
      breaks: true,
      gfm: true,
    });
  }

  /**
   * Processes thinking tags in a message
   */
  private processThinkingTags(message: string): string {
    const thinkTagStart = message.indexOf("<think>");
    const thinkTagEnd = message.indexOf("</think>");

    if (thinkTagStart === -1) {
      return message;
    }

    const beforeThink = message.substring(0, thinkTagStart);
    let afterThink = "";
    let thinkContent = "";

    if (thinkTagEnd > thinkTagStart) {
      thinkContent = message.substring(
        thinkTagStart + "<think>".length,
        thinkTagEnd,
      );
      afterThink = message.substring(thinkTagEnd + "</think>".length);
    } else {
      thinkContent = message.substring(thinkTagStart + "<think>".length);
    }

    const sanitizedThinkContent = this.sanitizeHtml(thinkContent);
    const thinkHtml = this.createThinkingHtml(sanitizedThinkContent);

    return beforeThink + "\n\n" + thinkHtml + "\n\n" + afterThink;
  }

  /**
   * Sanitizes HTML content
   */
  private sanitizeHtml(content: string): string {
    return content
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;");
  }

  /**
   * Creates HTML for thinking sections
   */
  private createThinkingHtml(content: string): string {
    return `<div class="thinking-container">
            <details>
                <summary>💡 Thinking...</summary>
                <div class="thinking-content">${content.trim()}</div>
            </details>
        </div>`;
  }

  /**
   * Sets up external link handling for processed content
   */
  private setupExternalLinks(container: HTMLElement): void {
    const links = container.querySelectorAll("a[href]");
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
  }

  /**
   * Sets up thinking section toggle event listeners
   */
  private setupThinkingToggles(container: HTMLElement): void {
    const details = container.querySelectorAll(".thinking-container details");
    details.forEach((detail) => {
      detail.addEventListener("toggle", () => {
        // Dispatch a custom event that bubbles up
        const event = new CustomEvent("thinking-toggled", {
          bubbles: true,
          detail: { expanded: (detail as HTMLDetailsElement).open },
        });
        container.dispatchEvent(event);
      });
    });
  }

  /**
   * Processes a raw message and returns processed HTML
   */
  public processMessage(message: string): ProcessedMessage {
    const hasThinking = message.includes("<think>");
    const processedMessage = this.processThinkingTags(message);
    const html = this.marked.parse(processedMessage) as string;

    return {
      html,
      hasThinking,
    };
  }

  /**
   * Renders processed message to a DOM element
   */
  public renderToElement(
    message: string,
    container: HTMLElement,
  ): ProcessedMessage {
    const processed = this.processMessage(message);
    container.innerHTML = processed.html;
    this.setupExternalLinks(container);
    this.setupThinkingToggles(container);
    return processed;
  }

  /**
   * Creates a demo message for testing
   */
  public static createDemoMessage(): string {
    return `# Welcome! 👋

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
def fibonacci(n):
    if n <= 1:
        return n
    else:
        return fibonacci(n-1) + fibonacci(n-2)

def factorial(n):
    if n == 0:
        return 1
    else:
        return n * factorial(n-1)

def gcd(a, b):
    if b == 0:
        return a
    else:
        return gcd(b, a % b)

def lcm(a, b):
    return abs(a*b) // gcd(a, b)

def quick_sort(arr):
    if len(arr) <= 1:
        return arr
    pivot = arr[len(arr) // 2]
    left = [x for x in arr if x < pivot]
    middle = [x for x in arr if x == pivot]
    right = [x for x in arr if x > pivot]
    return quick_sort(left) + middle + quick_sort(right)

\`\`\`

- List item 1
- List item 2

1. Number 1
2. Number 2
`;
  }
}

// Export a singleton instance for convenience
export const messageProcessor = new MessageProcessor();
