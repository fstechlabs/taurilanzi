<script setup lang="ts">
import { Copy } from '@lucide/vue'
import { keyRadius } from '~/lib/dock'

/** The ghost is as tall as a small key, and as wide as the key dragged. */
const HEIGHT = 56

const { drag } = useKeyDrag()
</script>

<template>
  <Teleport to="body">
    <div
      v-if="drag?.image"
      class="pointer-events-none fixed z-50 -translate-x-1/2 -translate-y-1/2"
      :style="{ left: `${drag.x}px`, top: `${drag.y}px` }"
    >
      <img
        :src="drag.image"
        alt=""
        class="opacity-90 shadow-2xl ring-2 ring-sky-400"
        :style="{ height: `${HEIGHT}px`, width: `${HEIGHT * drag.aspect}px`, borderRadius: keyRadius(drag.aspect) }"
      >
      <span
        v-if="drag.copy"
        class="absolute -right-2 -bottom-2 flex size-5 items-center justify-center rounded-full bg-emerald-500 text-white shadow ring-2 ring-black"
      >
        <Copy class="size-3" :stroke-width="2.5" />
      </span>
    </div>
  </Teleport>
</template>
