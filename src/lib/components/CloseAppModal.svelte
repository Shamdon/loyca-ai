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
        onOpenChange: (open: boolean) => void;
    }

    let { open = $bindable(), onOpenChange }: Props = $props();

    async function handleConfirmClose() {
        try {
            await invoke("close_app");
        } catch (error) {
            console.error("Failed to close app:", error);
        }
    }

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
                    <DialogTitle>Close Application</DialogTitle>
                    <DialogDescription class="mt-1">
                        Are you sure you want to close Loyca.ai?
                    </DialogDescription>
                </div>
            </div>
        </DialogHeader>
        <DialogFooter class="gap-2">
            <Button variant="outline" onclick={handleCancel}>Cancel</Button>
            <Button variant="destructive" onclick={handleConfirmClose}>
                Close App
            </Button>
        </DialogFooter>
    </DialogContent>
</Dialog>
