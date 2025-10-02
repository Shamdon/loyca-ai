// src/lib/utils/messageParser.ts
import { Marked } from "marked";
import { markedHighlight } from "marked-highlight";
import hljs from "highlight.js";

// Define the structure for each part of the message
export type MessagePart =
  | { type: "markdown"; content: string }
  | { type: "thinking"; content: string };

// We'll reuse the 'marked' setup for markdown rendering
const marked = new Marked(
  markedHighlight({
    langPrefix: "hljs language-",
    highlight(code, lang) {
      const language = hljs.getLanguage(lang) ? lang : "plaintext";
      return hljs.highlight(code, { language }).value;
    },
  }),
);
marked.setOptions({
  breaks: true,
  gfm: true,
});

// The main parsing function
export function parseMessage(text: string): MessagePart[] {
  if (!text) return [];

  // This regex splits the text by <think>...</think> tags, keeping the tags
  const splitRegex = /(<think>[\s\S]*?<\/think>)/g;
  const fragments = text.split(splitRegex).filter(Boolean); // Filter out empty strings

  const parts: MessagePart[] = fragments.map((fragment) => {
    if (fragment.startsWith("<think>") && fragment.endsWith("</think>")) {
      // Extract content from within the <think> tags
      const content = fragment.slice("<think>".length, -"</think>".length);
      return { type: "thinking", content: content.trim() };
    } else {
      // Everything else is markdown
      return { type: "markdown", content: fragment };
    }
  });

  return parts;
}

// A utility to render markdown content to HTML
export function renderMarkdown(markdownContent: string): string {
  return marked.parse(markdownContent) as string;
}

// You can keep the demo message function here if you like
export function createDemoMessage(): string {
  return `# Welcome! 👋

Click my avatar to hide or show this message.

<think>
Here's a breakdown of the plan:
1. Greet the user.
2. Explain how to use the interface.
3. Provide a code example.
4. Show off the new "thinking" feature.
</think>

You can find a link [here](https://tauri.app).

\`\`\`python
def main():
    print("Hello, Svelte Components!")
\`\`\`
`;
}
