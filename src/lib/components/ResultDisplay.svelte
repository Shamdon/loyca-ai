<script lang="ts">
    import { type Screenshot, type UserIntentionHistory } from "$lib/types";
    import * as Card from "$lib/components/ui/card";
    import * as Alert from "$lib/components/ui/alert";
    import {
        Terminal,
        Brain,
        Target,
        Tag,
        Camera,
        FileText,
    } from "lucide-svelte";

    let { screenshot, userIntention, error } = $props<{
        screenshot: Screenshot | null;
        userIntention: UserIntentionHistory | null;
        error?: string;
    }>();
</script>

<Card.Root class="min-h-[300px]">
    <Card.Header>
        <Card.Title>Result</Card.Title>
        <Card.Description>
            {#if userIntention}
                <div class="flex items-center gap-2 font-semibold text-sm">
                    <Brain class="h-4 w-4" />
                    User Intention Results
                </div>
            {:else if screenshot}
                <div class="flex items-center gap-2 font-semibold text-sm">
                    <Camera class="h-4 w-4" />
                    Screenshot Analysis
                </div>
            {/if}
        </Card.Description>
    </Card.Header>
    <Card.Content class="space-y-4">
        {#if error}
            <Alert.Root variant="destructive">
                <Terminal class="h-4 w-4" />
                <Alert.Title>Error</Alert.Title>
                <Alert.Description>{error}</Alert.Description>
            </Alert.Root>
        {:else if screenshot}
            <div class="space-y-3">
                <div class="space-y-2">
                    <img
                        src={screenshot.screenshot_url}
                        alt="Screenshot preview"
                        class="max-h-64 w-full rounded-md border object-contain"
                    />
                    <div class="text-center text-sm text-muted-foreground">
                        <p>
                            {screenshot.title} ({screenshot.process_name})
                        </p>
                    </div>
                </div>

                <div class="space-y-2">
                    <div class="flex items-center gap-2 font-semibold text-sm">
                        <FileText class="h-4 w-4" />
                        Description:
                    </div>
                    <div
                        class="text-sm text-muted-foreground p-3 bg-muted rounded-md"
                    >
                        {screenshot.llm_description}
                    </div>
                </div>

                <div class="space-y-2">
                    <div class="flex items-center gap-2 font-semibold text-sm">
                        <Tag class="h-4 w-4" />
                        Keywords:
                    </div>
                    <div
                        class="text-sm text-muted-foreground p-3 bg-muted rounded-md"
                    >
                        {screenshot.llm_keywords}
                    </div>
                </div>

                <div class="space-y-2">
                    <div class="flex items-center gap-2 font-semibold text-sm">
                        <Target class="h-4 w-4" />
                        Category:
                    </div>
                    <div
                        class="text-sm text-muted-foreground p-3 bg-muted rounded-md"
                    >
                        {screenshot.llm_category}
                    </div>
                </div>
            </div>
        {:else if userIntention}
            <div class="space-y-3">
                <div class="space-y-2">
                    <div class="flex items-center gap-2 font-semibold text-sm">
                        <Target class="h-4 w-4" />
                        Intention:
                    </div>
                    <div
                        class="text-sm text-muted-foreground p-3 bg-muted rounded-md"
                    >
                        {userIntention.llm_user_intention}
                    </div>
                </div>

                <div class="space-y-2">
                    <div class="font-semibold text-sm">State:</div>
                    <div
                        class="text-sm text-muted-foreground p-3 bg-muted rounded-md"
                    >
                        {userIntention.llm_user_state}
                    </div>
                </div>

                {#if userIntention.llm_keywords}
                    <div class="space-y-2">
                        <div
                            class="flex items-center gap-2 font-semibold text-sm"
                        >
                            <Tag class="h-4 w-4" />
                            Keywords:
                        </div>
                        <div
                            class="text-sm text-muted-foreground p-3 bg-muted rounded-md"
                        >
                            {userIntention.llm_keywords}
                        </div>
                    </div>
                {/if}

                <div class="text-xs text-muted-foreground">
                    Analyzed at: {new Date(
                        userIntention.created_at,
                    ).toLocaleString()}
                </div>
            </div>
        {/if}
    </Card.Content>
</Card.Root>
