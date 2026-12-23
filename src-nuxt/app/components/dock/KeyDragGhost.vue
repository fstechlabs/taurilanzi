<script setup lang="ts">
import { ChevronLeft, ChevronRight, Copy } from '@lucide/vue'
import { keyRadius } from '~/lib/dock'

/** The ghost is as tall as a small key, and as wide as what is dragged. */
const HEIGHT = 56

const { drag } = useKeyDrag()
</script>

<template>
  <Teleport to="body">
    <div
      v-if="drag"
      class="pointer-events-none fixed z-50 -translate-x-1/2 -translate-y-1/2"
      :style="{ left: `${drag.x}px`, top: `${drag.y}px` }"
    >
      <img
        v-if="drag.what.type === 'key'"
        :src="drag.what.image"
        alt=""
        class="opacity-90 shadow-2xl ring-2 ring-sky-400"
        :style="{ height: `${HEIGHT}px`, width: `${HEIGHT * drag.what.aspect}px`, borderRadius: keyRadius(drag.what.aspect) }"
      >
      <div
        v-else-if="drag.what.type === 'pageButton'"
        class="grid place-items-center rounded-full bg-[radial-gradient(circle_at_35%_30%,#2e2e2e,#0d0d0d_70%)] text-neutral-400 opacity-90 shadow-2xl ring-2 ring-sky-400"
        :style="{ height: `${HEIGHT}px`, width: `${HEIGHT}px` }"
      >
        <ChevronLeft v-if="drag.what.step < 0" class="size-1/2" />
        <ChevronRight v-else class="size-1/2" />
      </div>
      <div
        v-else
        class="relative rounded-full bg-[radial-gradient(circle_at_35%_30%,#3a3a3a,#111_70%)] opacity-90 shadow-2xl ring-2 ring-sky-400"
        :style="{ height: `${HEIGHT}px`, width: `${HEIGHT}px` }"
      >
        <span class="absolute top-[8%] left-1/2 h-[22%] w-[5%] -translate-x-1/2 rounded-full bg-neutral-300" />
      </div>
      <span
        v-if="drag.copy"
        class="absolute -right-2 -bottom-2 flex size-5 items-center justify-center rounded-full bg-emerald-500 text-white shadow ring-2 ring-black"
      >
        <Copy class="size-3" :stroke-width="2.5" />
      </span>
    </div>
  </Teleport>
</template>
