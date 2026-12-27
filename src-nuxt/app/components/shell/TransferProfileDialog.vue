<script setup lang="ts">
import { ArrowRight, Check, Info, TriangleAlert } from '@lucide/vue'
import { commands } from '~/ipc/bindings'
import { dialNumber, isDial } from '~/lib/dock'
import { failure } from '~/lib/errors'
import type { TransferPlan } from '~/types/engine'

const open = defineModel<boolean>('open', { required: true })
const props = defineProps<{ device: string, profileId: string, profileName: string }>()

const { snapshot, modelOf } = useEngine()
const { t } = useI18n()

/** The docks the profile can go to: every one but its own. */
const targets = computed(() => (snapshot.value?.devices ?? []).filter(d => d.id !== props.device))
const model = computed(() => modelOf(snapshot.value?.devices.find(d => d.id === props.device)?.model))
const target = ref<string | null>(null)
const plan = ref<TransferPlan | null>(null)
const working = ref(false)
const error = ref<string | null>(null)

watch(open, (visible) => {
  if (visible) {
    target.value = targets.value[0]?.id ?? null
    error.value = null
  }
}, { immediate: true })

watch([target, open], async ([device, visible]) => {
  plan.value = null
  if (!device || !visible) {
    return
  }
  try {
    plan.value = await call(commands.transferPlan(props.profileId, device))
  }
  catch (err) {
    error.value = failure(t('shell.transfer.errors.plan'), err)
  }
}, { immediate: true })

const fits = computed(() => Boolean(plan.value && !plan.value.removed.length && !plan.value.unsupported.length))

/** A key or a dial of the profile's own dock, as the editor names it. */
function describe(key: { page_name: string, index: number }) {
  if (isDial(model.value, key.index)) {
    return t('shell.transfer.dial', { page: key.page_name, number: dialNumber(model.value, key.index) })
  }
  return t('shell.transfer.key', { page: key.page_name, number: key.index + 1 })
}

/** The profile, or its copy, goes to the other dock, which the editor shows next. */
async function transfer(copy: boolean) {
  const device = target.value
  if (!device) {
    return
  }
  working.value = true
  error.value = null
  try {
    await call(commands.transferProfile(props.profileId, device, copy))
    await call(commands.focusDevice(device))
    open.value = false
  }
  catch (err) {
    error.value = failure(copy ? t('shell.transfer.errors.copy') : t('shell.transfer.errors.move'), err)
  }
  finally {
    working.value = false
  }
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="sm:max-w-md" data-profile-transfer>
      <DialogHeader>
        <DialogTitle>{{ t('shell.transfer.title', { name: props.profileName }) }}</DialogTitle>
        <DialogDescription>{{ t('shell.transfer.hint') }}</DialogDescription>
      </DialogHeader>
      <div class="flex flex-col gap-3 text-sm">
        <Select v-model="target">
          <SelectTrigger :aria-label="t('shell.transfer.target')">
            <SelectValue :placeholder="t('shell.transfer.target')" />
          </SelectTrigger>
          <SelectContent>
            <SelectItem v-for="device in targets" :key="device.id" :value="device.id">
              {{ device.name }}
            </SelectItem>
          </SelectContent>
        </Select>
        <div v-if="fits" class="flex items-center gap-2.5 rounded-lg border border-emerald-500/30 bg-emerald-500/10 p-3 text-emerald-300" data-transfer-fits>
          <Check class="size-4 shrink-0" />
          {{ t('shell.transfer.fits') }}
        </div>
        <template v-else-if="plan">
          <div v-if="plan.removed.length" class="flex gap-2.5 rounded-lg border border-amber-500/40 bg-amber-500/10 p-3 text-amber-200" data-transfer-removed>
            <TriangleAlert class="mt-0.5 size-4 shrink-0 text-amber-400" />
            <div class="flex min-w-0 flex-col gap-2">
              <p class="text-xs font-medium">
                {{ t('shell.transfer.removed') }}
              </p>
              <ul class="flex max-h-28 flex-wrap gap-1.5 overflow-y-auto">
                <li
                  v-for="key in plan.removed"
                  :key="`${key.page}:${key.index}`"
                  class="rounded-md border border-amber-500/30 bg-amber-500/10 px-1.5 py-0.5 text-[11px]"
                >
                  {{ describe(key) }}
                </li>
              </ul>
            </div>
          </div>
          <div v-if="plan.unsupported.length" class="flex gap-2.5 rounded-lg border border-amber-500/40 bg-amber-500/10 p-3 text-amber-200" data-transfer-unsupported>
            <TriangleAlert class="mt-0.5 size-4 shrink-0 text-amber-400" />
            <div class="flex min-w-0 flex-col gap-2">
              <p class="text-xs font-medium">
                {{ t('shell.transfer.unsupported') }}
              </p>
              <ul class="flex max-h-28 flex-wrap gap-1.5 overflow-y-auto">
                <li
                  v-for="key in plan.unsupported"
                  :key="`${key.page}:${key.index}`"
                  class="rounded-md border border-amber-500/30 bg-amber-500/10 px-1.5 py-0.5 text-[11px]"
                >
                  {{ describe(key) }}
                </li>
              </ul>
            </div>
          </div>
        </template>
        <div v-if="plan?.only_profile" class="flex gap-2.5 rounded-lg border bg-neutral-800/40 p-3 text-xs text-muted-foreground" data-transfer-only>
          <Info class="mt-0.5 size-4 shrink-0" />
          {{ t('shell.transfer.onlyProfile') }}
        </div>
        <p v-if="error" class="text-xs text-destructive">
          {{ error }}
        </p>
      </div>
      <DialogFooter>
        <Button variant="outline" @click="open = false">
          {{ t('shell.transfer.cancel') }}
        </Button>
        <Button variant="outline" :disabled="!plan || working" data-transfer-copy @click="transfer(true)">
          {{ t('shell.transfer.copy') }}
        </Button>
        <Button :disabled="!plan || plan.only_profile || working" data-transfer-move @click="transfer(false)">
          {{ t('shell.transfer.move') }}
          <ArrowRight class="size-4" />
        </Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
