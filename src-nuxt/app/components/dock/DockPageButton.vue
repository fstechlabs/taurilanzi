<script setup lang="ts">
import { ChevronLeft, ChevronRight } from '@lucide/vue'
import { failure } from '~/lib/errors'
import { commands } from '~/ipc/bindings'

const props = defineProps<{ page: string, index: number, step: number, compact?: boolean }>()

const { t } = useI18n()
const { show } = useToasts()
const { snapshot } = useEngine()
/** With one page there is nowhere to go: said before, not found out on a click. */
const alone = computed(() => (snapshot.value?.pages.length ?? 0) < 2)
const title = computed(() => alone.value ? t('dock.pageButton.onePage') : `${label.value} · ${t('dock.pageButton.hint')}`)
const label = computed(() => t(props.step < 0 ? 'dock.pageButton.previous' : 'dock.pageButton.next'))

/** The button moves the dock as on the device: here it stands in for it. */
async function press() {
  if (alone.value) {
    return
  }
  try {
    await call(commands.pressKey(props.page, props.index, 'press'))
  }
  catch (err) {
    show(label.value, failure(t('dock.pageButton.failed'), err))
  }
}
</script>

<template>
  <button
    type="button"
    class="nopan absolute grid place-items-center rounded-full bg-[radial-gradient(circle_at_35%_30%,#2e2e2e,#0d0d0d_70%)] text-neutral-500 ring-offset-black transition outline-none aria-[disabled=false]:hover:text-neutral-200 aria-[disabled=false]:hover:ring-2 aria-[disabled=false]:hover:ring-neutral-600 aria-disabled:cursor-default aria-disabled:opacity-40 focus-visible:ring-2 focus-visible:ring-ring"
    :class="props.compact ? 'ring-offset-1' : 'ring-offset-2'"
    :aria-label="label"
    :title="title"
    :aria-disabled="alone"
    :data-page-button="props.step"
    @click="press"
  >
    <ChevronLeft v-if="props.step < 0" class="size-1/2" />
    <ChevronRight v-else class="size-1/2" />
  </button>
</template>
