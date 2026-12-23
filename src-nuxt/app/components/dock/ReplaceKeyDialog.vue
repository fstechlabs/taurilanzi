<script setup lang="ts">
import type { Dragged } from '~/composables/useKeyDrag'

const { t } = useI18n()
const { replacing, confirmReplace, cancelReplace } = useKeyDrag()

/** Kept while the dialog closes, so its texts do not change on the way out. */
const type = ref<Dragged['type']>('key')
watch(replacing, (value) => {
  if (value) {
    type.value = value.type
  }
})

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
        <DialogTitle>{{ t(`dock.${type}.replaceTitle`) }}</DialogTitle>
        <DialogDescription>{{ t(`dock.${type}.replaceBody`) }}</DialogDescription>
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
