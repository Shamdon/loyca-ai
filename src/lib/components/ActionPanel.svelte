<script lang="ts">
    import { createEventDispatcher } from "svelte";
    import { Button } from "$lib/components/ui/button";
    import * as Card from "$lib/components/ui/card";
    import * as Select from "$lib/components/ui/select";
    import { Input } from "$lib/components/ui/input";
    import { Label } from "$lib/components/ui/label";

    import {
        Camera,
        Monitor,
        Sparkles,
        Trash2,
        AppWindow,
    } from "lucide-svelte";

    let { onTakeScreenshot } = $props<{
        onTakeScreenshot: (mode: "fullscreen" | "window") => void;
    }>();
</script>

<Card.Root>
    <Card.Header>
        <Card.Title>Actions</Card.Title>
        <Card.Description
            >Capture your screen and send it for analysis.
        </Card.Description>
    </Card.Header>
    <Card.Content class="space-y-4">
        <div class="grid grid-cols-2 gap-4">
            <Button
                variant="outline"
                class="w-full"
                onclick={() => onTakeScreenshot("fullscreen")}
            >
                <Monitor class="mr-2 h-4 w-4" />
                Full Screen
            </Button>
            <Button
                variant="outline"
                class="w-full"
                onclick={() => onTakeScreenshot("window")}
            >
                <AppWindow class="mr-2 h-4 w-4" />
                Active Window
            </Button>
        </div>
    </Card.Content>
</Card.Root>
