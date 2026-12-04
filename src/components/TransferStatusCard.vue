<script setup lang="ts">
import { computed, ref } from 'vue';
import type { TransferSnapshot } from '../types/hermod';
import type { Messages } from '../i18n';
import { formatBytes, formatRate } from '../utils/formatters';

const props = defineProps<{
  status: TransferSnapshot;
  quiet: boolean;
  operating: boolean;
  themeMode: 'light' | 'dark';
  accent: string;
  l: Messages;
}>();

const emit = defineEmits<{
  cancel: [];
}>();

const copiedCode = ref(false);
const copiedDigest = ref(false);

const success = computed(
  () =>
    props.status.phase === 'completed' &&
    !props.status.cancelled &&
    props.status.error === null,
);

const progressPercent = computed(() => {
  if (success.value) return 100;
  const total = props.status.total;
  if (total === null || total <= 0) return 0;
  return Math.min(99, Math.max(0, (props.status.bytes / total) * 100));
});

const indeterminate = computed(
  () => !success.value && !props.status.done && (props.status.total === null || props.status.total <= 0),
);

const phaseLabel = computed(() => {
  switch (props.status.phase) {
    case 'preparing_source':
      return props.l.preparingSource;
    case 'connecting_signaling':
      return props.l.connectingSignaling;
    case 'waiting_for_peer':
      return props.l.waitingForPeer;
    case 'sending':
      return props.l.sending;
    case 'receiving':
      return props.l.receiving;
    case 'completed':
      return props.l.completed;
    case 'cancelled':
      return props.l.cancelled;
    case 'failed':
      return props.l.failed;
  }
});

const phaseIcon = computed(() => {
  switch (props.status.phase) {
    case 'preparing_source':
      return 'ms-Icon--Document';
    case 'connecting_signaling':
      return 'ms-Icon--Sync';
    case 'waiting_for_peer':
      return 'ms-Icon--Devices3';
    case 'sending':
      return 'ms-Icon--Upload';
    case 'receiving':
      return 'ms-Icon--Download';
    case 'completed':
      return 'ms-Icon--Completed';
    case 'cancelled':
      return 'ms-Icon--Cancel';
    case 'failed':
      return 'ms-Icon--ErrorBadge';
  }
});

const rate = computed(() => {
  // 后端 10Hz 采样的平滑瞬时速率优先；不可用时退回全程平均速率。
  const smooth = props.status.rate_bps;
  if (smooth !== null && smooth > 0) return smooth;
  return props.status.elapsed > 0 ? props.status.bytes / props.status.elapsed : 0;
});

async function copyText(value: string, which: 'code' | 'digest') {
  try {
    await navigator.clipboard.writeText(value);
    if (which === 'code') {
      copiedCode.value = true;
      setTimeout(() => {
        copiedCode.value = false;
      }, 1600);
    } else {
      copiedDigest.value = true;
      setTimeout(() => {
        copiedDigest.value = false;
      }, 1600);
    }
  } catch {
    // ignore clipboard failures
  }
}
</script>

<template>
  <section class="fluent-card p-5 flex flex-col gap-4" aria-live="polite">
    <div class="flex items-center gap-3">
      <div
        class="w-9 h-9 rounded-lg flex items-center justify-center shrink-0"
        :style="{
          background: status.error ? 'var(--hermod-danger-bg)' : 'var(--hermod-accent-tint)',
          color: status.error ? 'var(--hermod-danger)' : 'var(--hermod-accent)',
        }"
      >
        <i class="ms-Icon text-base" :class="phaseIcon" />
      </div>
      <div class="min-w-0 flex-1">
        <div class="text-[15px] font-semibold" style="color: var(--hermod-text);">
          {{ phaseLabel }}
        </div>
      </div>
      <span
        v-if="status.transport"
        class="fluent-mono text-[11px] font-semibold px-2.5 py-1 rounded-md"
        style="background: var(--hermod-card-alt); border: 1px solid var(--hermod-border); color: var(--hermod-text-secondary);"
      >
        {{ status.transport }}
      </span>
    </div>

    <div
      v-if="status.code"
      class="fluent-card-accent p-3.5 flex flex-col sm:flex-row sm:items-center justify-between gap-3"
    >
      <div class="min-w-0">
        <div class="text-xs font-medium mb-1" style="color: var(--hermod-text-secondary);">
          {{ l.transferCode }}
        </div>
        <div
          class="fluent-mono text-lg sm:text-xl font-semibold tracking-wide break-all select-all"
          style="color: var(--hermod-text);"
        >
          {{ status.code }}
        </div>
      </div>
      <fv-button
        :theme="themeMode"
        :icon="copiedCode ? 'CheckMark' : 'Copy'"
        :border-radius="6"
        class="shrink-0 self-start sm:self-center"
        @click="copyText(status.code, 'code')"
      >
        {{ copiedCode ? l.copied : l.copy }}
      </fv-button>
    </div>

    <template v-if="!quiet">
      <div class="flex flex-col gap-2">
        <fv-progress-bar
          :model-value="progressPercent"
          :loading="indeterminate"
          :foreground="status.error ? 'var(--hermod-danger)' : accent"
          :theme="themeMode"
          :border-radius="4"
          class="w-full"
        />
        <div
          class="flex flex-wrap items-center gap-x-4 gap-y-1 text-[13px] fluent-mono"
          style="color: var(--hermod-text-secondary);"
        >
          <span>
            {{
              status.total === null
                ? formatBytes(status.bytes)
                : `${formatBytes(status.bytes)} / ${formatBytes(status.total)}`
            }}
          </span>
          <span v-if="!status.done">{{ formatRate(rate) }}</span>
          <span v-if="status.rtt_ms !== null">{{ `${status.rtt_ms.toFixed(1)} ms` }}</span>
        </div>
      </div>
    </template>

    <div
      v-if="status.error"
      class="text-[13.5px] px-3.5 py-2.5 rounded-lg break-words"
      style="background: var(--hermod-danger-bg); color: var(--hermod-danger);"
    >
      {{ status.error }}
    </div>

    <div
      v-if="status.digest"
      class="fluent-card-subtle px-3 py-2 flex items-center justify-between gap-2"
    >
      <div
        class="fluent-mono text-xs break-all select-all"
        style="color: var(--hermod-text-secondary);"
      >
        SHA-256: {{ status.digest }}
      </div>
      <fv-button
        :theme="themeMode"
        :icon="copiedDigest ? 'CheckMark' : 'Copy'"
        :font-size="12"
        :border-radius="6"
        class="shrink-0"
        @click="copyText(status.digest, 'digest')"
      >
        {{ copiedDigest ? l.copied : l.copy }}
      </fv-button>
    </div>

    <div v-if="!status.done" class="pt-1">
      <fv-button
        :theme="themeMode"
        icon="Cancel"
        :disabled="operating"
        :border-radius="6"
        @click="emit('cancel')"
      >
        {{ l.cancel }}
      </fv-button>
    </div>
  </section>
</template>
