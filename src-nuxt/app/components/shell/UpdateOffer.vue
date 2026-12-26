<script setup lang="ts">
import { Download, LoaderCircle } from '@lucide/vue'
import { failure } from '~/lib/errors'

const { t, locale } = useI18n()
const { offer, install, remindLater } = useUpdateOffer()

const available = computed(() => offer.value?.stage.kind === 'available' ? offer.value.stage : null)
const download = computed(() => offer.value?.stage.kind === 'downloading' ? offer.value.stage : null)
const percent = computed(() => {
  const { downloaded, total } = download.value ?? {}
  return downloaded !== undefined && total ? Math.floor(downloaded / total * 100) : null
})
const amount = computed(() => {
  if (!download.value) {
    return ''
  }
  const { downloaded, total } = download.value
  return total
    ? t('shell.update.downloadedOf', { downloaded: megabytes(downloaded), total: megabytes(total) })
    : t('shell.update.downloaded', { downloaded: megabytes(downloaded) })
})

function megabytes(bytes: number) {
  return (bytes / 1_000_000).toLocaleString(locale.value, { minimumFractionDigits: 1, maximumFractionDigits: 1 })
}
</script>

<template>
  <div
    v-if="offer"
    class="pointer-events-auto rounded-lg border bg-neutral-900 p-3 text-sm shadow-lg shadow-black/40"
    role="status"
    data-update-offer
    :data-update-stage="offer.stage.kind"
  >
    <div class="flex items-start gap-2.5">
      <Download v-if="available" class="mt-0.5 size-4 shrink-0 text-emerald-400" />
      <LoaderCircle v-else class="mt-0.5 size-4 shrink-0 animate-spin text-muted-foreground" />
      <div class="min-w-0 flex-1">
        <p class="font-medium">
          {{ t('shell.update.title', { version: offer.version }) }}
        </p>
        <p v-if="available?.failure" class="mt-0.5 text-xs break-words text-destructive" data-update-failure>
          {{ failure(t('shell.update.failed'), available.failure) }}
        </p>
        <p v-else class="mt-0.5 text-xs text-muted-foreground">
          {{ available ? t('shell.update.body') : download ? t('shell.update.downloading') : t('shell.update.installing') }}
        </p>
        <div v-if="download" class="mt-2" aria-live="off" data-update-progress>
          <Progress v-if="percent !== null" :model-value="percent" :aria-label="t('shell.update.downloading')" />
          <p class="mt-1.5 flex justify-between text-xs text-muted-foreground tabular-nums">
            <span>{{ amount }}</span>
            <span v-if="percent !== null">{{ percent }} %</span>
          </p>
        </div>
        <ExternalLink :href="offer.notes_url" class="mt-1.5 text-xs" data-update-changes>
          {{ t('shell.update.changes') }}
        </ExternalLink>
      </div>
    </div>
    <div v-if="available" class="mt-3 flex justify-end gap-2">
      <Button variant="ghost" size="sm" @click="remindLater">
        {{ t('shell.update.later') }}
      </Button>
      <Button size="sm" @click="install">
        {{ available.failure ? t('shell.update.retry') : t('shell.update.install') }}
      </Button>
    </div>
  </div>
</template>
