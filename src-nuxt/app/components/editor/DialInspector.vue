<script setup lang="ts">
import { Check, CircleDot, RotateCcw, RotateCw, Trash2 } from '@lucide/vue'
import { useLocalStorage } from '@vueuse/core'
import { commands } from '~/ipc/bindings'
import type { DeepReadonly } from 'vue'
import type { KeyRef } from '~/composables/useWorkspace'
import { dialNumber } from '~/lib/dock'
import { failure } from '~/lib/errors'
import { KEY_DRAFT, KEY_TARGET } from '~/lib/actions/key-draft'
import { editingDial } from '~/lib/actions/plugins'
import type { Action, DialInput, Key } from '~/types/engine'

/** The same widths as the key inspector, which shares its place and its saved width. */
const DEFAULT_WIDTH = 500
const MIN_WIDTH = 340
const MAX_WIDTH = 900
/** Edits are saved a moment after the last one, as in the key inspector. */
const SAVE_MS = 400

const props = defineProps<{ target: KeyRef }>()
const { t } = useI18n()
const { snapshot, model } = useEngine()
const { pages } = useWorkspace()

const width = useLocalStorage('inspector-width', DEFAULT_WIDTH)
let resizing: { x: number, width: number } | null = null

function startResize(event: PointerEvent) {
  resizing = { x: event.clientX, width: width.value }
  ;(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId)
}

function resize(event: PointerEvent) {
  if (resizing) {
    width.value = Math.round(Math.min(MAX_WIDTH, Math.max(MIN_WIDTH, resizing.width + resizing.x - event.clientX)))
  }
}

provide(KEY_DRAFT, ref(null))
provide(KEY_TARGET, toRef(props, 'target'))

editingDial.value = true
onBeforeUnmount(() => {
  editingDial.value = false
})

const stored = computed(() => snapshot.value?.pages.find(p => p.id === props.target.page)?.keys[props.target.index] ?? null)
const pageName = computed(() => pages.value.find(p => p.id === props.target.page)?.name ?? '')
const title = computed(() => t('editor.dial.title', { number: dialNumber(model.value, props.target.index) }))

interface Draft { press: Action[], left: Action[], right: Action[] }

function draftOf(key: DeepReadonly<Key> | null): Draft {
  return {
    press: structuredClone(toRaw(key?.actions ?? [])) as Action[],
    left: structuredClone(toRaw(key?.turns?.left ?? [])) as Action[],
    right: structuredClone(toRaw(key?.turns?.right ?? [])) as Action[],
  }
}

const draft = ref<Draft>(draftOf(stored.value))
const status = ref<'saved' | 'saving'>('saved')
const error = ref<string | null>(null)
let timer: ReturnType<typeof setTimeout> | undefined
let pending = false

function keyOf(value: Draft): Key | null {
  if (!value.press.length && !value.left.length && !value.right.length) {
    return null
  }
  return {
    kind: null,
    appearance: { background: { type: 'solid', color: { r: 0, g: 0, b: 0 } }, layers: [] },
    actions: value.press,
    double_press: [],
    long_press: [],
    second_state: null,
    turns: value.left.length || value.right.length ? { left: value.left, right: value.right } : null,
  }
}

const same = (a: Draft, b: Draft) => JSON.stringify(a) === JSON.stringify(b)

watch(() => `${props.target.page}:${props.target.index}`, () => {
  void flush()
  draft.value = draftOf(stored.value)
  error.value = null
})

watch(stored, (key) => {
  if (!pending) {
    draft.value = draftOf(key)
  }
})

watch(draft, (value) => {
  if (same(value, draftOf(stored.value))) {
    return
  }
  pending = true
  status.value = 'saving'
  clearTimeout(timer)
  timer = setTimeout(flush, SAVE_MS)
}, { deep: true })

async function flush() {
  clearTimeout(timer)
  if (!pending) {
    return
  }
  pending = false
  const key = keyOf(draft.value)
  const { page, index } = props.target
  error.value = null
  try {
    await call(key ? commands.setKey(page, index, key) : commands.clearKey(page, index))
    status.value = 'saved'
  }
  catch (err) {
    status.value = 'saved'
    error.value = failure(t('editor.dial.errors.save'), err)
  }
}

onBeforeUnmount(flush)

async function clear() {
  draft.value = { press: [], left: [], right: [] }
  await flush()
}

const configured = computed(() => Boolean(stored.value))

/** Does on the computer what turning or pressing the dial on the dock would. */
async function simulate(input: DialInput) {
  error.value = null
  try {
    await call(commands.tryDial(props.target.page, props.target.index, input))
  }
  catch (err) {
    error.value = failure(t('editor.dial.errors.try'), err)
  }
}
</script>

<template>
  <aside class="relative flex shrink-0 flex-col border-l bg-neutral-900/40" :style="{ width: `${width}px` }" data-dial-inspector>
    <div
      class="absolute inset-y-0 -left-1 z-10 w-2 cursor-col-resize transition-colors hover:bg-sky-500/40"
      role="separator"
      aria-orientation="vertical"
      :aria-label="t('editor.inspector.resize')"
      @pointerdown.prevent="startResize"
      @pointermove="resize"
      @pointerup="resizing = null"
      @pointercancel="resizing = null"
      @dblclick="width = DEFAULT_WIDTH"
    />
    <ScrollArea class="min-h-0 flex-1">
      <div class="flex flex-col items-center gap-2 border-b p-5">
        <div class="relative size-20 rounded-full bg-[radial-gradient(circle_at_35%_30%,#3a3a3a,#111_70%)] ring-1 ring-white/10">
          <span class="absolute top-[8%] left-1/2 h-[22%] w-[5%] -translate-x-1/2 rounded-full bg-neutral-300" />
        </div>
        <p class="text-sm font-medium">
          {{ title }} · {{ pageName }}
        </p>
        <p class="text-center text-xs text-muted-foreground">
          {{ t('editor.dial.hint') }}
        </p>
      </div>

      <section
        v-for="list in [
          { id: 'left', icon: RotateCcw, label: 'editor.dial.left', hint: 'editor.dial.leftHint' },
          { id: 'right', icon: RotateCw, label: 'editor.dial.right', hint: 'editor.dial.rightHint' },
          { id: 'press', icon: CircleDot, label: 'editor.dial.press', hint: 'editor.dial.pressHint' },
        ] as const"
        :key="list.id"
        class="flex flex-col gap-3 border-b border-violet-950/70 bg-[#110e18] px-4 pt-3 pb-4"
        :data-dial-list="list.id"
      >
        <div class="flex items-center gap-2">
          <component :is="list.icon" class="size-3.5 text-violet-200/70" />
          <h2 class="text-[11px] font-semibold tracking-wider text-violet-200/70 uppercase">
            {{ t(list.label) }}
          </h2>
        </div>
        <p class="text-[11px] text-muted-foreground">
          {{ t(list.hint) }}
        </p>
        <ActionList
          v-model="draft[list.id]"
          :page="props.target.page"
          :no-lines="list.id !== 'press'"
          :empty="t('actions.list.empty')"
        />
      </section>
    </ScrollArea>

    <div class="flex flex-col gap-2 border-t p-3" data-dial-simulate>
      <p class="text-[11px] font-medium text-muted-foreground">
        {{ t('editor.dial.simulate') }}
      </p>
      <div class="grid grid-cols-3 gap-2">
        <Button variant="outline" size="sm" :disabled="!configured || status !== 'saved'" data-dial-turn="left" @click="simulate({ type: 'turn', steps: -1 })">
          <RotateCcw /> {{ t('editor.dial.turnLeft') }}
        </Button>
        <Button variant="outline" size="sm" :disabled="!configured || status !== 'saved'" data-dial-press @click="simulate({ type: 'press' })">
          <CircleDot /> {{ t('editor.dial.pressIt') }}
        </Button>
        <Button variant="outline" size="sm" :disabled="!configured || status !== 'saved'" data-dial-turn="right" @click="simulate({ type: 'turn', steps: 1 })">
          {{ t('editor.dial.turnRight') }} <RotateCw />
        </Button>
      </div>
      <div class="flex items-center gap-2">
        <p class="flex min-w-0 flex-1 items-center gap-1.5 text-xs" :class="error ? 'text-destructive' : 'text-muted-foreground'" data-save-status aria-live="polite">
          <template v-if="error">
            {{ error }}
          </template>
          <template v-else-if="status === 'saved'">
            <Check class="size-3.5" /> {{ t('editor.inspector.saved') }}
          </template>
          <template v-else>
            {{ t('editor.inspector.saving') }}
          </template>
        </p>
        <Button v-if="configured" variant="outline" size="icon" :aria-label="t('editor.dial.clear')" @click="clear">
          <Trash2 />
        </Button>
      </div>
    </div>
  </aside>
</template>
