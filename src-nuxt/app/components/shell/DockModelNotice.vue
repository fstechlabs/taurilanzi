<script setup lang="ts">
import { commands } from '~/ipc/bindings'
import { failure } from '~/lib/errors'

const { snapshot, modelOf } = useEngine()
const { t } = useI18n()

/** One dock at a time: the first the user is to be told about. */
const device = computed(() => snapshot.value?.devices.find(d => d.model_notice) ?? null)
const notice = computed(() => device.value?.model_notice ?? null)
const error = ref<string | null>(null)
const open = computed({
  get: () => Boolean(notice.value),
  set: (value) => {
    if (!value) {
      void dismiss()
    }
  },
})

watch(() => device.value?.id, () => {
  error.value = null
})

function nameOf(model: string) {
  return modelOf(model)?.name ?? model
}

async function choose(model: string) {
  const id = device.value?.id
  if (!id) {
    return
  }
  error.value = null
  try {
    await call(commands.setDeviceModel(id, model))
  }
  catch (err) {
    error.value = failure(t('shell.dockModel.errors.choose'), err)
  }
}

async function dismiss() {
  const id = device.value?.id
  if (!id) {
    return
  }
  try {
    await call(commands.dismissModelNotice(id))
  }
  catch (err) {
    error.value = failure(t('shell.dockModel.errors.dismiss'), err)
  }
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent v-if="device && notice" class="sm:max-w-md" data-dock-model-notice>
      <template v-if="notice.type === 'ask'">
        <DialogHeader>
          <DialogTitle>{{ t('shell.dockModel.askTitle') }}</DialogTitle>
          <DialogDescription>{{ t('shell.dockModel.askBody', { models: notice.models.map(nameOf).join(' / ') }) }}</DialogDescription>
        </DialogHeader>
        <div class="flex flex-col gap-2">
          <Button
            v-for="model in notice.models"
            :key="model"
            variant="outline"
            class="justify-start"
            :data-dock-model-choice="model"
            @click="choose(model)"
          >
            {{ nameOf(model) }}
            <span v-if="model === device.model" class="ml-auto text-xs text-muted-foreground">{{ t('shell.dockModel.current') }}</span>
          </Button>
        </div>
        <p class="text-xs text-muted-foreground">
          {{ t('shell.dockModel.askHint') }}
        </p>
      </template>
      <template v-else>
        <DialogHeader>
          <DialogTitle>{{ t('shell.dockModel.learnedTitle', { model: nameOf(device.model) }) }}</DialogTitle>
          <DialogDescription>
            {{ t('shell.dockModel.learnedBody', { name: device.name, from: nameOf(notice.from), to: nameOf(device.model) }) }}
          </DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <Button @click="dismiss">
            {{ t('shell.dockModel.understood') }}
          </Button>
        </DialogFooter>
      </template>
      <p v-if="error" class="text-xs text-destructive">
        {{ error }}
      </p>
    </DialogContent>
  </Dialog>
</template>
