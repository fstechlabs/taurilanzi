<script setup lang="ts">
import { Copy, Replace, Settings2, Trash2, TriangleAlert } from '@lucide/vue'
import type { DeepReadonly } from 'vue'
import { draftFromKey } from '~/composables/useKeyEditor'
import { keyRadius } from '~/lib/dock'
import { reasonOf } from '~/lib/errors'
import { hasTypeSettings, typeName } from '~/lib/key-kinds'
import type { Key } from '~/types/engine'

const props = defineProps<{
  page: string
  index: number
  imageUrl: string | null
  stored?: DeepReadonly<Key>
  pressed: boolean
  selected: boolean
  /** Width over height. */
  aspect: number
  /** Its action does not run on this dock. */
  unsupported?: boolean
  compact?: boolean
}>()

const emit = defineEmits<{ select: [index: number] }>()

const { t } = useI18n()
const keyDrag = useKeyDrag()
const contextMenu = useContextMenu()
const pages = usePages()
const { focus, select, setUpKey, changeKeyType } = useWorkspace()
const { show } = useToasts()
const configured = computed(() => Boolean(props.stored))
const slot = computed(() => ({ page: props.page, index: props.index }))
const over = computed(() => keyDrag.isOver(slot.value))
const lifted = computed(() => keyDrag.isDragging(slot.value))
const copying = computed(() => lifted.value && keyDrag.isCopying())

function menu(event: MouseEvent) {
  if (!props.stored) {
    contextMenu.open(event, [{ label: t('editor.type.choose'), icon: Settings2, run: () => setUpKey(props.page, props.index) }])
    return
  }
  const draft = draftFromKey(props.stored)
  contextMenu.open(event, [
    ...(hasTypeSettings(draft)
      ? [{ label: t('editor.type.configureLabel', { name: typeName(draft) }), icon: Settings2, run: () => setUpKey(props.page, props.index) }]
      : []),
    { label: t('editor.type.change'), icon: Replace, run: () => changeKeyType(props.page, props.index) },
    { label: t('dock.key.duplicate'), icon: Copy, run: duplicate },
    { label: t('dock.key.remove'), icon: Trash2, destructive: true, separated: true, run: () => pages.removeKey(props.page, props.index) },
  ])
}

/** The copy is selected; one that lands on a new page brings that page into view. */
async function duplicate() {
  try {
    const to = await pages.duplicateKey(slot.value)
    select(to.page, to.index)
    if (to.page !== props.page) {
      focus(to.page)
    }
  }
  catch (err) {
    show(t('dock.key.errors.duplicate'), reasonOf(err))
  }
}

function click() {
  if (!keyDrag.consumeClick()) {
    emit('select', props.index)
  }
}
</script>

<template>
  <div
    class="absolute"
    data-key-slot
    :data-page="props.page"
    :data-index="props.index"
  >
    <button
      type="button"
      :aria-label="t('dock.key.label', { n: props.index + 1 })"
      class="group nopan absolute inset-0 touch-none overflow-hidden bg-neutral-900 ring-offset-black transition outline-none select-none focus-visible:ring-2 focus-visible:ring-ring"
      :style="{ borderRadius: keyRadius(props.aspect) }"
      :class="[
        props.compact ? 'ring-offset-1' : 'ring-offset-2',
        over ? 'ring-2 ring-sky-400' : props.selected ? 'ring-2 ring-white' : 'hover:ring-2 hover:ring-neutral-600',
        props.pressed ? 'scale-95 brightness-125' : '',
        lifted && !copying ? 'opacity-30' : '',
        copying ? 'cursor-copy' : configured ? 'cursor-grab' : '',
      ]"
      @pointerdown="keyDrag.press($event, slot, configured ? props.imageUrl : null, props.aspect)"
      @pointermove="keyDrag.move"
      @pointerup="keyDrag.release"
      @pointercancel="keyDrag.release"
      @click="click"
      @contextmenu="menu"
    >
      <img
        v-if="configured && props.imageUrl"
        :src="props.imageUrl"
        alt=""
        class="pointer-events-none absolute inset-0 size-full object-fill"
        draggable="false"
      >
      <span
        v-else-if="!props.compact"
        class="absolute inset-0 flex items-center justify-center text-xs text-neutral-600 group-hover:text-neutral-400"
      >
        {{ t('dock.key.empty') }}
      </span>
      <span
        v-if="configured && props.unsupported"
        class="pointer-events-none absolute top-[6%] left-[6%] grid size-[22%] max-h-6 max-w-6 place-items-center rounded-full bg-amber-500 text-black"
        :title="t('dock.key.unsupported')"
        data-key-unsupported
      >
        <TriangleAlert class="size-[70%]" />
      </span>
    </button>
    <slot />
  </div>
</template>
