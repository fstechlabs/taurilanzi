<script setup lang="ts">
import { ChevronLeft, ChevronRight, ClipboardPaste, Copy, CopyPlus, Settings2, Trash2, TriangleAlert } from '@lucide/vue'

const props = defineProps<{
  page: string
  index: number
  step: number
  configured: boolean
  /** Pressing it does something of its own instead of changing the page. */
  custom: boolean
  pressed: boolean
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
const duplicate = useDuplicateKey()
const { select } = useWorkspace()
const slot = computed(() => ({ page: props.page, index: props.index }))
const over = computed(() => keyDrag.isOver(slot.value))
const lifted = computed(() => keyDrag.isDragging(slot.value))
const copying = computed(() => lifted.value && keyDrag.isCopying())
const label = computed(() => t(props.step < 0 ? 'dock.pageButton.left' : 'dock.pageButton.right'))
const title = computed(() => {
  if (props.custom) {
    return label.value
  }
  return `${label.value} · ${t(props.step < 0 ? 'dock.pageButton.previous' : 'dock.pageButton.next')}`
})

function pasteItem() {
  return {
    label: t('dock.pageButton.paste'),
    icon: ClipboardPaste,
    disabled: !keyCopy.canPaste(slot.value, 'pageButton'),
    run: () => keyCopy.paste(slot.value, 'pageButton'),
  }
}

function menu(event: MouseEvent) {
  contextMenu.open(event, [
    { label: t('dock.pageButton.configure'), icon: Settings2, run: () => select(props.page, props.index) },
    ...(props.configured
      ? [
          { label: t('dock.pageButton.copy'), icon: Copy, run: () => keyCopy.copy(slot.value, 'pageButton') },
          pasteItem(),
          { label: t('dock.pageButton.duplicate'), icon: CopyPlus, run: () => duplicate(slot.value, 'pageButton') },
          { label: t('dock.pageButton.remove'), icon: Trash2, destructive: true, separated: true, run: () => pages.removeKey(props.page, props.index) },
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
  <div class="absolute" data-page-button-slot :data-page="props.page" :data-index="props.index">
    <button
      type="button"
      class="nopan absolute inset-0 grid touch-none place-items-center rounded-full ring-offset-black transition outline-none select-none focus-visible:ring-2 focus-visible:ring-ring"
      :class="[
        props.compact ? 'ring-offset-1' : 'ring-offset-2',
        over ? 'ring-2 ring-sky-400' : props.selected ? 'ring-2 ring-white' : 'hover:ring-2 hover:ring-neutral-600',
        props.configured
          ? 'bg-[radial-gradient(circle_at_35%_30%,#6b6b6b,#262626_75%)] shadow-[inset_0_1px_1px_rgb(255_255_255/0.25)] text-white'
          : 'bg-[radial-gradient(circle_at_35%_30%,#1f1f1f,#0b0b0b_70%)] text-neutral-600 hover:text-neutral-400',
        props.pressed ? 'scale-95 brightness-125' : '',
        lifted && !copying ? 'opacity-30' : '',
        copying ? 'cursor-copy' : props.configured ? 'cursor-grab' : '',
      ]"
      :aria-label="label"
      :title="title"
      :data-page-button="props.step"
      :data-custom="props.custom"
      @pointerdown="keyDrag.press($event, slot, props.configured ? { type: 'pageButton', step: props.step } : null)"
      @pointermove="keyDrag.move"
      @pointerup="keyDrag.release"
      @pointercancel="keyDrag.release"
      @click="click"
      @contextmenu="menu"
    >
      <ChevronLeft v-if="props.step < 0" class="pointer-events-none size-1/2" />
      <ChevronRight v-else class="pointer-events-none size-1/2" />
      <span
        v-if="props.configured && props.unsupported"
        class="pointer-events-none absolute top-0 left-0 grid size-[36%] max-h-6 max-w-6 place-items-center rounded-full bg-amber-500 text-black"
        :title="t('dock.key.unsupported')"
        data-key-unsupported
      >
        <TriangleAlert class="size-[70%]" />
      </span>
    </button>
    <slot />
  </div>
</template>
