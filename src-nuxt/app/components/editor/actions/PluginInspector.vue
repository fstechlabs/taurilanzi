<script setup lang="ts">
import { ExternalLink, Settings2, TriangleAlert } from '@lucide/vue'
import { KEY_TARGET } from '~/lib/actions/key-draft'
import { findAction } from '~/lib/actions/plugins'
import { openExternal } from '~/lib/external'

const props = defineProps<{ action: string, id: string, settings?: unknown }>()

const { t } = useI18n()
const { catalog } = usePlugins()
const inspector = usePluginInspector()
const target = inject(KEY_TARGET, null)

const found = computed(() => findAction(catalog.value, props.action))
const running = computed(() => found.value?.plugin.connected ?? false)

function openPage() {
  inspector.open({ type: 'plugin', action: props.action, id: props.id, settings: props.settings }, target?.value?.index ?? 0)
}
</script>

<template>
  <div class="flex flex-col gap-3">
    <p v-if="!found" class="text-sm text-muted-foreground">
      {{ t('actions.pluginInspector.notInstalled') }}
    </p>
    <template v-else>
      <div v-if="!running" class="flex items-start gap-2 rounded-md border border-amber-500/40 bg-amber-500/10 p-2 text-xs text-amber-200">
        <TriangleAlert class="mt-0.5 size-4 shrink-0" />
        {{ found.plugin.run.state === 'unavailable' ? found.plugin.run.reason : t('actions.pluginInspector.notRunning') }}
      </div>
      <Button
        v-if="found.plugin.website"
        variant="ghost"
        size="sm"
        class="self-start text-muted-foreground"
        data-plugin-website
        @click="openExternal(found.plugin.website)"
      >
        <ExternalLink /> {{ t('actions.pluginInspector.website', { name: found.plugin.name }) }}
      </Button>
      <p v-if="!found.action.inspector" class="text-sm text-muted-foreground">
        {{ t('actions.pluginInspector.noSettings') }}
      </p>
      <Button
        v-else
        variant="outline"
        size="sm"
        class="self-start"
        data-open-plugin-inspector
        @click="openPage"
      >
        <Settings2 /> {{ t('actions.pluginInspector.open') }}
      </Button>
    </template>
  </div>
</template>
