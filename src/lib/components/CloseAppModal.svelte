<script lang="ts">
    import { invoke } from "@tauri-apps/api/core";
    import AlertModal from "./AlertModal.svelte";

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
</script>

<AlertModal
    {open}
    title="Close Application"
    description="Are you sure you want to close Loyca.ai?"
    buttonLabel="Close App"
    onConfirm={handleConfirmClose}
    {onOpenChange}
/>
