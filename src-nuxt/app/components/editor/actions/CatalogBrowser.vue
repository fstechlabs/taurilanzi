<script setup lang="ts">
import { Ban, Search, X } from '@lucide/vue'
import type { CatalogEntry, SectionId } from '~/lib/actions/catalog'
import { allSections, matchesQuery } from '~/lib/actions/catalog'
import { os } from '~/lib/os'

const props = defineProps<{
  pool: CatalogEntry[]
  /** Why an entry cannot be picked right now, if it cannot. */
  unavailable?: (entry: CatalogEntry) => string | null
  placeholder?: string
}>()
const emit = defineEmits<{ pick: [entry: CatalogEntry] }>()
const { t } = useI18n()

const query = ref('')
const section = ref<SectionId | 'all'>('all')
const showSoon = ref(true)
const onlyWithoutPermission = ref(false)

function visible(entry: CatalogEntry, id: SectionId | 'all') {
  return (id === 'all' || entry.section === id)
    && (showSoon.value || !entry.soon)
    && (!onlyWithoutPermission.value || !entry.accessibility)
    && matchesQuery(entry, query.value)
}

const results = computed(() => props.pool.filter(entry => visible(entry, section.value)))

const groups = computed(() => allSections()
  .map(s => ({ section: s, entries: results.value.filter(e => e.section === s.id) }))
  .filter(group => group.entries.length))

function count(id: SectionId | 'all') {
  return props.pool.filter(entry => visible(entry, id)).length
}

const sections = computed(() => allSections().filter(s => props.pool.some(e => e.section === s.id)))

function reason(entry: CatalogEntry) {
  return entry.soon ?? props.unavailable?.(entry) ?? null
}

/** Why it is off, shown apart from what the entry does; "soon" says it with its badge. */
function shownReason(entry: CatalogEntry) {
  return !entry.soon || entry.plugin ? reason(entry) : null
}

function pick(entry: CatalogEntry) {
  if (!reason(entry)) {
    emit('pick', entry)
  }
}

/** Enter picks the first result that can be picked. */
function pickFirst() {
  const first = results.value.find(entry => !reason(entry))
  if (first) {
    pick(first)
  }
}

const filtered = computed(() => Boolean(query.value) || section.value !== 'all' || !showSoon.value || onlyWithoutPermission.value)

function clearFilters() {
  query.value = ''
  section.value = 'all'
  showSoon.value = true
  onlyWithoutPermission.value = false
}
</script>

<template>
  <div class="flex min-h-0 flex-1 flex-col">
    <div class="relative border-b px-5 py-3">
      <Search class="pointer-events-none absolute top-1/2 left-7.5 size-4 -translate-y-1/2 text-muted-foreground" />
      <Input
        v-model="query"
        :placeholder="props.placeholder ?? t('actions.picker.searchPlaceholder')"
        class="pl-8"
        autofocus
        :aria-label="t('actions.picker.search')"
        @keydown.enter.prevent="pickFirst"
      />
      <button
        v-if="query"
        type="button"
        class="absolute top-1/2 right-7 -translate-y-1/2 text-muted-foreground hover:text-foreground"
        :aria-label="t('actions.picker.clearSearch')"
        @click="query = ''"
      >
        <X class="size-4" />
      </button>
    </div>

    <div class="flex min-h-0 flex-1">
      <nav class="flex w-52 shrink-0 flex-col gap-0.5 overflow-y-auto border-r p-3" :aria-label="t('actions.picker.sections')">
        <button
          v-for="item in [{ id: 'all' as const, name: t('actions.picker.all') }, ...sections]"
          :key="item.id"
          type="button"
          class="flex items-center justify-between rounded-md px-2.5 py-1.5 text-left text-sm transition-colors"
          :class="section === item.id ? 'bg-neutral-800 text-foreground' : 'text-muted-foreground hover:bg-neutral-800/50 hover:text-foreground'"
          :aria-pressed="section === item.id"
          :data-section="item.id"
          @click="section = item.id"
        >
          <span class="truncate">{{ item.name }}</span>
          <span class="text-xs tabular-nums opacity-70">{{ count(item.id) }}</span>
        </button>

        <div class="mt-auto flex flex-col gap-3 border-t pt-3">
          <label class="flex items-center justify-between gap-2 text-xs text-muted-foreground">
            {{ t('actions.picker.showSoon') }}
            <Switch v-model="showSoon" :aria-label="t('actions.picker.showSoon')" />
          </label>
          <label v-if="os !== 'windows'" class="flex items-center justify-between gap-2 text-xs text-muted-foreground">
            {{ t('actions.picker.noPermissions') }}
            <Switch v-model="onlyWithoutPermission" :aria-label="t('actions.picker.noPermissions')" />
          </label>
          <Button v-if="filtered" variant="ghost" size="sm" class="justify-start" @click="clearFilters">
            <X /> {{ t('actions.picker.clearFilters') }}
          </Button>
        </div>
      </nav>

      <div class="min-h-0 flex-1 overflow-y-auto p-4" role="list" :aria-label="t('actions.picker.actions')">
        <p v-if="!groups.length" class="py-16 text-center text-sm text-muted-foreground">
          {{ t('actions.picker.noResults') }}
        </p>
        <section v-for="group in groups" :key="group.section.id" class="mb-5 last:mb-0">
          <header class="mb-2 flex flex-wrap items-baseline gap-x-2">
            <h3 class="text-sm font-semibold">
              {{ group.section.name }}
            </h3>
            <p class="text-xs text-muted-foreground">
              {{ group.section.description }}
            </p>
          </header>
          <div class="grid grid-cols-1 gap-2 md:grid-cols-2">
            <button
              v-for="entry in group.entries"
              :key="entry.id"
              type="button"
              role="listitem"
              class="flex items-start gap-3 rounded-lg border p-3 text-left transition-colors"
              :class="[
                reason(entry) ? 'cursor-not-allowed' : 'hover:border-sky-500/60 hover:bg-sky-500/5',
                entry.setup === 'basic' ? 'border-sky-500/40 bg-sky-500/5' : '',
              ]"
              :aria-disabled="Boolean(reason(entry))"
              :aria-label="entry.name"
              :data-entry="entry.id"
              :title="reason(entry) ?? entry.description"
              @click="pick(entry)"
            >
              <img v-if="entry.image" :src="entry.image" alt="" class="size-8 shrink-0 rounded-md bg-neutral-800 object-cover" :class="reason(entry) ? 'opacity-50' : ''">
              <div v-else class="flex size-8 shrink-0 items-center justify-center rounded-md bg-sky-500/15 text-sky-400" :class="reason(entry) ? 'opacity-50' : ''">
                <component :is="entry.icon" class="size-4" />
              </div>
              <div class="min-w-0 flex-1">
                <p class="text-sm font-medium" :class="reason(entry) ? 'opacity-50' : ''">
                  {{ entry.name }}
                </p>
                <p class="text-xs text-muted-foreground" :class="reason(entry) ? 'opacity-50' : ''">
                  {{ entry.description }}
                </p>
                <p v-if="shownReason(entry)" class="mt-1 flex items-start gap-1 text-xs text-amber-300" data-unavailable-reason>
                  <Ban class="mt-0.5 size-3 shrink-0" />
                  {{ shownReason(entry) }}
                </p>
                <div v-if="entry.soon || entry.accessibility || entry.navigates || entry.plugin" class="mt-1.5 flex flex-wrap gap-1" :class="reason(entry) ? 'opacity-50' : ''">
                  <Badge v-if="entry.soon" variant="secondary">
                    {{ t(entry.plugin ? 'actions.picker.unavailable' : 'actions.picker.soon') }}
                  </Badge>
                  <Badge v-if="entry.plugin" variant="outline">
                    {{ t('actions.picker.plugin') }}
                  </Badge>
                  <Badge v-if="entry.accessibility" variant="outline">
                    {{ t(`actions.picker.accessibility.${os}`) }}
                  </Badge>
                  <Badge v-if="entry.navigates" variant="outline">
                    {{ t('actions.picker.movesDock') }}
                  </Badge>
                </div>
              </div>
            </button>
          </div>
        </section>
      </div>
    </div>
  </div>
</template>
