<script setup lang="ts">
import { ClipboardPaste, Copy, CopyPlus, Settings2, Trash2, TriangleAlert } from '@lucide/vue'

const props = defineProps<{
  page: string
  index: number
  /** Its number from the left, as the app names it. */
  number: number
  configured: boolean
  selected: boolean
  unsupported?: boolean
  compact?: boolean
}>()

const emit = defineEmits<{ select: [index: number] }>()

const { t } = useI18n()
const contextMenu = useContextMenu()
const pages = usePages()
const keyDrag = useKeyDrag()
const keyCopy = useKeyCopy()
const { select } = useWorkspace()
const duplicate = useDuplicateKey()
const slot = computed(() => ({ page: props.page, index: props.index }))
const over = computed(() => keyDrag.isOver(slot.value))
const lifted = computed(() => keyDrag.isDragging(slot.value))
const copying = computed(() => lifted.value && keyDrag.isCopying())

function pasteItem() {
  return {
    label: t('dock.dial.paste'),
    icon: ClipboardPaste,
    disabled: !keyCopy.canPaste(slot.value, 'dial'),
    run: () => keyCopy.paste(slot.value, 'dial'),
  }
}

function menu(event: MouseEvent) {
  contextMenu.open(event, [
    { label: t('dock.dial.configure'), icon: Settings2, run: () => select(props.page, props.index) },
    ...(props.configured
      ? [
          { label: t('dock.dial.copy'), icon: Copy, run: () => keyCopy.copy(slot.value, 'dial') },
          pasteItem(),
          { label: t('dock.dial.duplicate'), icon: CopyPlus, run: () => duplicate(slot.value, 'dial') },
          { label: t('dock.dial.remove'), icon: Trash2, destructive: true, separated: true, run: () => pages.removeKey(props.page, props.index) },
        ]
      : [pasteItem()]),
  ])
}

function click() {
  if (!keyDrag.consumeClick()) {
    emit('select', props.index)
  }
}
</script>

<template>
  <div class="absolute" data-dial-slot :data-page="props.page" :data-index="props.index">
    <button
      type="button"
      :aria-label="t('dock.dial.label', { n: props.number })"
      class="nopan absolute inset-0 touch-none rounded-full ring-offset-black transition outline-none select-none focus-visible:ring-2 focus-visible:ring-ring"
      :class="[
        props.compact ? 'ring-offset-1' : 'ring-offset-2',
        over ? 'ring-2 ring-sky-400' : props.selected ? 'ring-2 ring-white' : 'hover:ring-2 hover:ring-neutral-600',
        props.configured
          ? 'bg-[radial-gradient(circle_at_35%_30%,#6b6b6b,#262626_75%)] shadow-[inset_0_1px_1px_rgb(255_255_255/0.25)]'
          : 'bg-[radial-gradient(circle_at_35%_30%,#1f1f1f,#0b0b0b_70%)]',
        lifted && !copying ? 'opacity-30' : '',
        copying ? 'cursor-copy' : props.configured ? 'cursor-grab' : '',
      ]"
      @pointerdown="keyDrag.press($event, slot, props.configured ? { type: 'dial' } : null)"
      @pointermove="keyDrag.move"
      @pointerup="keyDrag.release"
      @pointercancel="keyDrag.release"
      @click="click"
      @contextmenu="menu"
    >
      <span class="pointer-events-none absolute top-[8%] left-1/2 h-[22%] w-[5%] -translate-x-1/2 rounded-full transition-colors" :class="props.configured ? 'bg-white' : 'bg-neutral-700'" />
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
