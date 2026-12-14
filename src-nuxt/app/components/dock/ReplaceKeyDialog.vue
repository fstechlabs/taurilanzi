<script setup lang="ts">
const { t } = useI18n()
const { replacing, confirmReplace, cancelReplace } = useKeyDrag()

const open = computed({
  get: () => Boolean(replacing.value),
  set: (value) => {
    if (!value) {
      cancelReplace()
    }
  },
})
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="sm:max-w-sm" data-replace-key>
      <DialogHeader>
        <DialogTitle>{{ t('dock.key.replaceTitle') }}</DialogTitle>
        <DialogDescription>{{ t('dock.key.replaceBody') }}</DialogDescription>
      </DialogHeader>
      <DialogFooter>
        <Button variant="outline" @click="cancelReplace">
          {{ t('editor.canvas.cancel') }}
        </Button>
        <Button variant="destructive" @click="confirmReplace">
          {{ t('dock.key.replace') }}
        </Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
