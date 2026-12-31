<script setup lang="ts">
import { computed, ref, useId } from "vue";
import { useI18n } from "vue-i18n";
import { AppIcon, toast } from "@ui";
import { transferStore as state } from "@/stores/transfer";
import { settingsStore } from "@/stores/settings";
import { throughput, duration, formatBytes } from "@/ui/shared/format";

const { t } = useI18n();
const m = computed(() => state.metrics!);
const pack = computed(() => m.value.pack);
const done = computed(() => state.phase === "completed");
const sending = computed(() => state.direction === "send");
const bits = ref(false);
const raw = ref(false);
const expanded = ref(false);
const hidden = computed(() => settingsStore.settings?.hideNetwork !== false);
const rate = (value: number) => throughput(value, bits.value);
const history = computed(() => Math.max(1, Math.min(Math.ceil(m.value.elapsedMs / 1000), 60)));
const chart = computed(() => {
  const points = state.samples;
  const value = (p: (typeof points)[number]) => (raw.value ? p.raw : p.rate);
  const max = Math.max(...points.map(value), 1);
  const end = points.at(-1)?.ms ?? 0;
  const span = Math.max(1, end - (points[0]?.ms ?? 0));
  return points
    .map((p) => (100 * (1 - (end - p.ms) / span)).toFixed(2) + "," + (29 - (26 * value(p)) / max).toFixed(2))
    .join(" ");
});
const gradient = useId();
const ends = computed(() => {
  const here = {
    label: t("stats.here"),
    ip: m.value.localIp ?? m.value.routeHint,
    estimated: !m.value.localIp && !!m.value.routeHint,
    icon: __HERMOD_PLATFORM__ === "android" ? ("phone" as const) : ("desktop" as const),
  };
  const peer = { estimated: false, label: t("stats.peer"), ip: m.value.peerIp, icon: "devices" as const };
  return sending.value ? [here, peer] : [peer, here];
});
function shorten(ip: string | null) {
  if (hidden.value) return "••••";
  if (!ip) return t("shell.unavailable");
  return ip.length > 15 ? ip.slice(0, 4) + "…" + ip.slice(-5) : ip;
}
async function copy(ip: string) {
  if (hidden.value) return;
  try {
    await navigator.clipboard.writeText(ip);
    toast.success(t("common.copied"));
  } catch {
    toast.error(t("common.copyFailed"));
  }
}
const savings = computed(() => (pack.value?.bytes ? 100 * (1 - state.bytes / pack.value.bytes) : null));
</script>
<template>
  <div class="monitor tnum">
    <div v-if="state.ipFamily" class="route">
      <button type="button" class="route-title" :aria-expanded="expanded" @click="expanded = !expanded">
        <span class="link-type">QUIC · {{ state.ipFamily }}</span>
        <span
          >{{ t("stats.addresses") }} <AppIcon name="chevron-down" :size="16" :class="expanded && 'rotate-180'"
        /></span>
      </button>
      <div class="endpoints">
        <template v-for="(end, i) in ends" :key="i">
          <span v-if="i" class="arrow" :class="{ moving: !done && state.speed }" aria-hidden="true"></span>
          <div class="endpoint">
            <span class="device"><AppIcon :name="end.icon" :size="23" /></span>
            <strong>{{ end.label }} · {{ t(i ? "stats.receiver" : "stats.sender") }}</strong>
            <bdi>{{ !hidden && end.estimated ? "≈ " : "" }}{{ shorten(end.ip) }}</bdi>
          </div>
        </template>
      </div>
      <div class="reveal" :class="{ open: expanded }" :inert="!expanded">
        <div>
          <p v-if="hidden" class="mt-3">{{ t("stats.hidden") }}</p>
          <template v-else>
            <template v-for="(end, i) in ends" :key="i">
              <button
                v-if="end.ip"
                class="full"
                type="button"
                @click="copy(end.ip)"
                :aria-label="t('common.copy') + ' ' + end.ip"
              >
                <span
                  >{{ end.label }}{{ end.estimated ? " · " + t("stats.estimate") : ""
                  }}<bdi>{{ end.ip }}</bdi></span
                ><AppIcon name="copy" />
              </button>
            </template>
          </template>
        </div>
      </div>
    </div>
    <p v-else-if="!done">{{ t("stats.connecting") }}</p>
    <div class="readings">
      <div class="speeds">
        <button type="button" :aria-label="t('stats.unit')" @click="bits = !bits">
          <span>{{ t(done ? "stats.avg" : "stats.wire") }} <AppIcon name="transfer" :size="13" /></span>
          <strong>{{ rate(done ? m.average : (state.speed ?? 0)) }}</strong>
        </button>
        <div v-if="pack && !done">
          <span>{{ t("stats.process") }}</span
          ><strong>{{ rate(pack.speed) }}</strong>
        </div>
        <div v-else>
          <span>{{ t(done ? "stats.peak" : "stats.elapsed") }}</span
          ><strong>{{ done ? rate(m.peak) : duration(m.elapsedMs) }}</strong>
        </div>
      </div>
      <template v-if="state.samples.length > 1">
        <svg
          viewBox="0 0 100 31"
          class="spark"
          preserveAspectRatio="none"
          role="img"
          :aria-label="t(raw ? 'stats.process' : 'stats.wire')"
        >
          <defs>
            <linearGradient :id="gradient" x2="0" y2="1">
              <stop stop-color="currentColor" stop-opacity=".25" />
              <stop offset="1" stop-color="currentColor" stop-opacity=".01" />
            </linearGradient>
          </defs>
          <polygon :points="'0,31 ' + chart + ' 100,31'" :fill="'url(#' + gradient + ')'" />
          <polyline
            :points="chart"
            fill="none"
            stroke="currentColor"
            stroke-width="2"
            stroke-linejoin="round"
            vector-effect="non-scaling-stroke"
          />
        </svg>
        <div class="axis">
          <span>{{ t("stats.history", { n: history }) }}</span>
          <button v-if="pack" type="button" @click="raw = !raw">
            {{ t(raw ? "stats.process" : "stats.wire") }} <AppIcon name="transfer" :size="14" />
          </button>
          <span>{{ done ? duration(m.elapsedMs) : t("stats.now") }}</span>
        </div>
      </template>
      <dl>
        <template v-if="done || pack"
          ><dt>{{ t("stats.elapsed") }}</dt>
          <dd>{{ duration(m.elapsedMs) }}</dd></template
        >
        <template v-if="!done && state.total && state.speed && state.bytes < state.total"
          ><dt>{{ t("stats.eta") }}</dt>
          <dd>≈ {{ duration((1000 * (state.total - state.bytes)) / state.speed) }}</dd></template
        >
        <template v-if="pack">
          <dt>{{ t("stats.files") }} · {{ t("stats.folders") }}</dt>
          <dd>
            {{ pack.files.toLocaleString() }} · {{ pack.folders.toLocaleString()
            }}<span v-if="!done"> · {{ pack.filesPerSec }} {{ t("stats.fps") }}</span>
          </dd>
          <dt>{{ t("stats.read") }}</dt>
          <dd>{{ formatBytes(pack.bytes) }}</dd>
        </template>
        <template v-if="state.total == null || done"
          ><dt>{{ t(sending ? "stats.sent" : "stats.received") }}</dt>
          <dd>{{ formatBytes(state.bytes) }}</dd></template
        >
        <template v-if="done && savings !== null"
          ><dt>{{ t(savings >= 0 ? "stats.saving" : "stats.extra") }}</dt>
          <dd>{{ Math.abs(savings).toFixed(1) }}%</dd></template
        >
      </dl>
      <p v-if="pack && !done" class="current truncate" :title="pack.current">
        {{ t(pack.current ? "stats.processing" : pack.files ? "stats.verify" : "stats.loading") }}
        {{ pack.current }}
      </p>
      <p v-if="done" class="verified"><AppIcon name="check" :size="18" /> {{ t("stats.verified") }}</p>
      <p v-else-if="state.total != null && state.bytes >= state.total">{{ t("stats.verify") }}</p>
    </div>
    <details>
      <summary>{{ t("stats.details") }}</summary>
      <dl>
        <dt>{{ t("stats.avg") }}</dt>
        <dd>{{ rate(m.average) }}</dd>
        <dt>{{ t("stats.peak") }}</dt>
        <dd>{{ rate(m.peak) }}</dd>
        <template v-if="m.streams"
          ><dt>{{ t("stats.streams") }}</dt>
          <dd>{{ m.streams }}</dd></template
        >
        <template v-if="m.rttMs != null"
          ><dt>{{ t("stats.rtt") }}</dt>
          <dd>{{ m.rttMs.toFixed(1) }} ms</dd></template
        >
        <template v-if="m.loss != null"
          ><dt>{{ t("stats.loss") }}</dt>
          <dd>{{ m.loss.toFixed(2) }}%</dd></template
        >
        <template v-if="m.congestion"
          ><dt>{{ t("stats.cc") }}</dt>
          <dd>{{ m.congestion.toUpperCase() }}</dd></template
        >
        <template v-if="pack?.level"
          ><dt>Zstd</dt>
          <dd>{{ pack.level }}</dd>
          <dt>{{ t("stats.threads") }}</dt>
          <dd>{{ pack.workers }}</dd></template
        >
      </dl>
    </details>
  </div>
</template>
<style scoped>
.monitor {
  display: grid;
  gap: 8px;
  min-width: 0;
  grid-template-columns: minmax(0, 1fr);
  font-size: 13px;
  container-type: inline-size;
}
.route {
  background: var(--hm-path-bg, var(--h-accent-soft));
  border-radius: 14px;
  padding: 2px 10px 12px;
}
.route-title,
.full,
.axis,
.speeds {
  display: flex;
  align-items: center;
  justify-content: space-between;
  width: 100%;
  gap: 8px;
  flex-wrap: wrap;
}
.route-title,
.full,
.axis button,
summary {
  min-height: 38px;
  cursor: pointer;
}
.route-title span,
.axis button,
.speeds span,
.verified {
  display: flex;
  align-items: center;
  gap: 5px;
}
.link-type,
.axis button,
.verified,
summary {
  color: var(--h-accent);
  font-weight: 550;
}
.endpoints {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 12% minmax(0, 1fr);
  text-align: center;
  gap: 3px;
}
.endpoint {
  display: flex;
  align-items: center;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}
.endpoint strong {
  font-size: 13px;
  font-weight: 550;
}
.device {
  display: grid;
  place-items: center;
  background: var(--colorNeutralBackground1);
  color: var(--h-accent);
  width: 44px;
  height: 42px;
  border-radius: 14px;
}
.arrow {
  position: relative;
  background: color-mix(in srgb, currentColor 35%, transparent);
  color: var(--h-accent);
  height: 2px;
  margin-top: 20px;
}
.arrow:after {
  content: "";
  width: 9px;
  height: 9px;
  border-top: 2px solid;
  border-right: 2px solid;
  transform: rotate(45deg);
  position: absolute;
  right: 0;
  top: -3.5px;
}
.moving:before {
  content: "";
  position: absolute;
  top: -2px;
  width: 12px;
  height: 6px;
  border-radius: 4px;
  background: currentColor;
  animation: travel 1.65s ease-in-out infinite;
}
@keyframes travel {
  0% {
    left: 0;
    opacity: 0;
  }
  20%,
  70% {
    opacity: 1;
  }
  100% {
    left: calc(100% - 12px);
    opacity: 0;
  }
}
bdi {
  display: block;
  direction: ltr;
  font-variant-numeric: tabular-nums;
  overflow-wrap: anywhere;
  font-size: 12px;
}
.full {
  text-align: start;
  flex-wrap: nowrap;
  padding: 6px 0;
}
.full span {
  min-width: 0;
}
.reveal {
  display: grid;
  grid-template-rows: 0fr;
  transition: grid-template-rows 0.22s ease;
}
.reveal.open {
  grid-template-rows: 1fr;
}
.reveal > div {
  overflow: hidden;
  min-height: 0;
}
.speeds {
  align-items: end;
}
.speeds button {
  text-align: start;
  cursor: pointer;
}
.speeds strong {
  font-weight: 550;
  font-size: clamp(18px, 5cqw, 22px);
  letter-spacing: -0.02em;
  white-space: nowrap;
}
.speeds button strong {
  color: var(--h-accent);
  font-size: clamp(21px, 7cqw, 32px);
}
.speeds > div {
  text-align: end;
  margin-inline-start: auto;
}
.speeds > div span {
  justify-content: end;
}
.speeds span,
.axis,
dt,
.current,
.endpoint bdi {
  color: var(--colorNeutralForeground2);
  font-size: 12px;
}
.endpoint bdi {
  font-size: clamp(10px, 4cqw, 13px);
  line-height: 1.4;
  max-width: 100%;
}
.spark {
  width: 100%;
  height: clamp(44px, 16cqw, 100px);
  margin-top: 8px;
  color: var(--h-accent);
}
.axis {
  min-height: 26px;
}
dl {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1.45fr);
  gap: 6px;
  margin-top: 8px;
  align-items: baseline;
}
dd {
  text-align: end;
  margin: 0;
  overflow-wrap: anywhere;
}
.current,
.verified {
  margin: 9px 0 0;
  min-height: 20px;
}
details {
  border-top: 1px solid var(--colorNeutralStroke2);
}
summary {
  padding-block: 9px;
}
@media (pointer: coarse) {
  summary,
  .route-title,
  .full,
  .axis button {
    min-height: 44px;
  }
}
@media (prefers-reduced-motion: reduce) {
  .moving:before {
    animation: none;
  }
  .reveal {
    transition: none;
  }
}
</style>
