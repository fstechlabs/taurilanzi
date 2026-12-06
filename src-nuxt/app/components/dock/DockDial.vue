<script setup lang="ts">
import { RotateCcw, RotateCw, Trash2, TriangleAlert } from '@lucide/vue'

const props = defineProps<{
  page: string
  index: number
  /** Its number from the left, as the app names it. */
  number: number
  configured: boolean
  selected: boolean
  turns: boolean
  unsupported?: boolean
  compact?: boolean
}>()

const emit = defineEmits<{ select: [index: number] }>()

const { t } = useI18n()
const contextMenu = useContextMenu()
const pages = usePages()

function menu(event: MouseEvent) {
  contextMenu.open(event, props.configured
    ? [{ label: t('dock.dial.remove'), icon: Trash2, destructive: true, run: () => pages.removeKey(props.page, props.index) }]
    : [])
}
</script>

<template>
  <div class="absolute" data-dial-slot :data-page="props.page" :data-index="props.index">
    <button
      type="button"
      :aria-label="t('dock.dial.label', { n: props.number })"
      class="group nopan absolute inset-0 rounded-full bg-[radial-gradient(circle_at_35%_30%,#3a3a3a,#111_70%)] ring-offset-black transition outline-none select-none focus-visible:ring-2 focus-visible:ring-ring"
      :class="[
        props.compact ? 'ring-offset-1' : 'ring-offset-2',
        props.selected ? 'ring-2 ring-white' : 'hover:ring-2 hover:ring-neutral-600',
      ]"
      @click="emit('select', props.index)"
      @contextmenu="menu"
    >
      <span class="pointer-events-none absolute top-[8%] left-1/2 h-[22%] w-[5%] -translate-x-1/2 rounded-full bg-neutral-300" />
      <span
        v-if="props.configured && !props.compact"
        class="pointer-events-none absolute inset-x-0 bottom-[16%] flex justify-center gap-[6%] text-sky-300"
      >
        <RotateCcw v-if="props.turns" class="size-[24%]" />
        <span v-else class="mt-[10%] size-[10%] rounded-full bg-sky-400" />
        <RotateCw v-if="props.turns" class="size-[24%]" />
      </span>
      <span v-else-if="props.configured" class="pointer-events-none absolute bottom-[18%] left-1/2 size-[16%] -translate-x-1/2 rounded-full bg-sky-400" />
      <span
        v-if="props.configured && props.unsupported"
        class="pointer-events-none absolute top-0 left-0 grid size-[30%] max-h-6 max-w-6 place-items-center rounded-full bg-amber-500 text-black"
        :title="t('dock.key.unsupported')"
        data-key-unsupported
      >
        <TriangleAlert class="size-[70%]" />
      </span>
    </button>
    <slot />
  </div>
</template>
