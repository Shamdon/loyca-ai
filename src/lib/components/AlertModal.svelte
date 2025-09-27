<script lang="ts">
    import {
        Dialog,
        DialogContent,
        DialogDescription,
        DialogFooter,
        DialogHeader,
        DialogTitle,
    } from "$lib/components/ui/dialog";
    import Button from "$lib/components/ui/button/button.svelte";
    import { invoke } from "@tauri-apps/api/core";
    import { TriangleAlert } from "lucide-svelte";

    interface Props {
        open: boolean;
        title: string;
        description: string;
        buttonLabel: string;
        onConfirm: () => void;
        onOpenChange: (open: boolean) => void;
    }

    let {
        open = $bindable(),
        title,
        description,
        buttonLabel,
        onConfirm,
        onOpenChange,
    }: Props = $props();

    function handleCancel() {
        onOpenChange(false);
    }
</script>

<Dialog bind:open {onOpenChange}>
    <DialogContent class="sm:max-w-[425px]">
        <DialogHeader>
            <div class="flex items-center gap-3">
                <div
                    class="flex h-10 w-10 items-center justify-center rounded-full bg-amber-100"
                >
                    <TriangleAlert class="h-5 w-5 text-amber-600" />
                </div>
                <div>
                    <DialogTitle>{title}</DialogTitle>
                    <DialogDescription class="mt-1">
                        {description}
                    </DialogDescription>
                </div>
            </div>
        </DialogHeader>
        <DialogFooter class="gap-2">
            <Button variant="outline" onclick={handleCancel}>Cancel</Button>
            <Button variant="destructive" onclick={onConfirm}>
                {buttonLabel}
            </Button>
        </DialogFooter>
    </DialogContent>
</Dialog>
