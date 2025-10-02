<script lang="ts">
    import * as Accordion from "$lib/components/ui/accordion";
    import MarkdownBlock from "./MarkdownBlock.svelte";

    let { content = "", onToggled = () => {} } = $props<{
        content: string;
        onToggled: () => void;
    }>();
</script>

<div class="thinking-container my-4">
    <Accordion.Root class="w-full">
        <Accordion.Item value="item-1">
            <Accordion.Trigger
                class="text-sm font-medium"
                onmousedown={onToggled}
                ontouchend={onToggled}
            >
                💡 Thinking...
            </Accordion.Trigger>
            <Accordion.Content>
                <div class="thinking-content text-xs">
                    <MarkdownBlock {content} />
                </div>
            </Accordion.Content>
        </Accordion.Item>
    </Accordion.Root>
</div>
