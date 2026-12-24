<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { useRoute } from "vue-router";

import AppIcon from "../shared/Icon.vue";
import type { IconName } from "../shared/icons";
import { navItems } from "../shared/nav";
import { toast } from "../shared/toast";
import { appStore } from "@/stores/app";
import { inboxStore } from "@/stores/inbox";
import { transferStore } from "@/stores/transfer";

const { t } = useI18n();
const route = useRoute();

const iconMap: Record<string, IconName> = {
  transfer: "transfer",
  inbox: "inbox",
  devices: "devices",
  settings: "settings",
  diagnostics: "diagnostics",
};

const activeIndex = computed(() => {
  const index = navItems.findIndex((item) => item.route === route.path);
  return index >= 0 ? index : 0;
});

const pageDirection = ref<"right" | "left">("right");
watch(activeIndex, (next, previous) => {
  pageDirection.value = next >= previous ? "right" : "left";
});

const versionText = computed(() => (appStore.version ? `v${appStore.version}` : "—"));
const deviceShort = computed(() => (appStore.deviceId ? appStore.deviceId.slice(0, 8) : "—"));

const statusTone = computed(() => {
  switch (transferStore.phase) {
    case "preparing":
    case "waiting":
    case "transferring":
      return "accent";
    case "completed":
      return "success";
    case "failed":
      return "danger";
    case "cancelled":
      return "warning";
    default:
      return "neutral";
  }
});

async function copyDeviceId(): Promise<void> {
  if (!appStore.deviceId) return;
  try {
    await navigator.clipboard.writeText(appStore.deviceId);
    toast.success(t("common.copied"));
  } catch {
    toast.error(t("common.copyFailed"));
  }
}
</script>

<template>
  <!-- Windows 导航壳：左侧 Fluent NavigationView（图标 + 指示器滑动），底部状态栏，页面滑入过渡。 -->
  <div class="shell">
    <aside class="sidebar">
      <div class="brand">
        <span class="brand-mark" aria-hidden="true">
          <AppIcon name="transfer" :size="17" :stroke-width="1.8" />
        </span>
        <span class="brand-text">
          <span class="brand-name">Hermod</span>
          <span class="brand-sub">{{ t("app.slogan") }}</span>
        </span>
      </div>

      <nav class="nav" :style="{ '--nav-index': activeIndex }" :aria-label="t('shell.navigation')">
        <span class="nav-indicator" aria-hidden="true" />
        <router-link
          v-for="(item, index) in navItems"
          :key="item.name"
          :to="item.route"
          class="nav-item"
          :class="{ active: index === activeIndex }"
          :aria-current="index === activeIndex ? 'page' : undefined"
          :title="t(`nav.${item.name}`)"
        >
          <AppIcon :name="iconMap[item.name] ?? 'file'" :size="18" />
          <span class="nav-label">{{ t(`nav.${item.name}`) }}</span>
        </router-link>
      </nav>
    </aside>

    <div class="main">
      <main class="content">
        <router-view v-slot="{ Component }">
          <transition
            name="page"
            mode="out-in"
            :enter-from-class="pageDirection === 'right' ? 'page-from-right' : 'page-from-left'"
          >
            <component :is="Component" />
          </transition>
        </router-view>
      </main>

      <footer class="statusbar">
        <div class="status-group">
          <span class="version-badge">{{ versionText }}</span>
          <button
            class="status-item status-button"
            type="button"
            :title="appStore.deviceId || t('shell.deviceId')"
            :disabled="!appStore.deviceId"
            @click="copyDeviceId"
          >
            <span>{{ t("shell.deviceId") }}</span>
            <span class="h-mono">{{ deviceShort }}</span>
          </button>
        </div>
        <div class="status-group">
          <span class="status-transfer" :data-tone="statusTone">
            <span class="status-dot" aria-hidden="true" />
            {{ t(`transfer.status.${transferStore.phase}`) }}
          </span>
          <span class="status-item">{{ t("shell.inboxCount", { count: inboxStore.items.length }) }}</span>
        </div>
      </footer>
    </div>
  </div>
</template>

<style scoped>
.shell {
  display: flex;
  width: 100%;
  height: 100%;
  overflow: hidden;
  background: var(--h-background);
}

.sidebar {
  display: flex;
  flex-direction: column;
  width: 236px;
  flex-shrink: 0;
  padding: 12px 8px 10px;
  border-right: 1px solid var(--h-stroke);
  background: var(--h-layer);
  transition: width var(--h-motion-med) var(--h-ease-standard);
}

.brand {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 4px 8px 14px;
  min-width: 0;
}

.brand-mark {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 30px;
  height: 30px;
  flex-shrink: 0;
  border-radius: 7px;
  background: linear-gradient(
    135deg,
    var(--h-accent-light),
    var(--h-accent-dark)
  );
  color: var(--h-on-accent);
}

.brand-text {
  display: flex;
  flex-direction: column;
  gap: 1px;
  min-width: 0;
}

.brand-name {
  font-size: 14px;
  line-height: 18px;
  font-weight: 600;
  color: var(--h-foreground);
}

.brand-sub {
  font-size: 11px;
  line-height: 14px;
  color: var(--h-ink2);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.nav {
  position: relative;
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding: 4px 0;
}

.nav-indicator {
  position: absolute;
  left: 0;
  top: 0;
  width: 3px;
  height: 16px;
  border-radius: 2px;
  background: var(--h-accent);
  transform: translateY(calc(var(--nav-index) * 44px + 16px));
  transition: transform var(--h-motion-slow) var(--h-ease-standard);
  pointer-events: none;
}

.nav-item {
  display: flex;
  align-items: center;
  gap: 12px;
  height: 40px;
  padding: 0 12px;
  border-radius: 6px;
  color: var(--h-foreground);
  font-size: 13px;
  font-weight: 500;
  text-decoration: none;
  white-space: nowrap;
  overflow: hidden;
  transition: background-color var(--h-motion-fast) linear;
}

.nav-item:hover {
  background: var(--h-hover);
}

.nav-item:active {
  background: var(--h-pressed);
}

.nav-item:focus-visible {
  outline: 2px solid var(--h-focus);
  outline-offset: -2px;
}

.nav-item.active {
  background: var(--h-accent-soft);
  color: var(--h-foreground);
}

.nav-item.active :deep(.h-icon) {
  color: var(--h-accent);
}

.nav-label {
  overflow: hidden;
  text-overflow: ellipsis;
}

.main {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-width: 0;
  min-height: 0;
}

.content {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 28px 36px 36px;
}

.statusbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  height: 32px;
  flex-shrink: 0;
  padding: 0 14px;
  border-top: 1px solid var(--h-stroke);
  background: var(--h-layer);
  color: var(--h-ink2);
  font-size: 12px;
  line-height: 16px;
  user-select: none;
}

.status-group {
  display: flex;
  align-items: center;
  gap: 14px;
  min-width: 0;
}

.version-badge {
  display: inline-flex;
  align-items: center;
  height: 20px;
  padding: 0 8px;
  border: 1px solid var(--h-stroke);
  border-radius: 999px;
  background: var(--h-control);
  color: var(--h-ink2);
  font-size: 11px;
  font-weight: 600;
  white-space: nowrap;
}

.status-item {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.status-button {
  padding: 0;
  border: none;
  background: transparent;
  color: inherit;
  font-size: 12px;
  cursor: pointer;
}

.status-button:hover:not(:disabled) {
  color: var(--h-foreground);
}

.status-button:disabled {
  cursor: default;
}

.status-transfer {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  white-space: nowrap;
}

.status-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--h-ink3);
}

.status-transfer[data-tone="accent"] .status-dot {
  background: var(--h-accent);
}

.status-transfer[data-tone="success"] .status-dot {
  background: var(--h-success);
}

.status-transfer[data-tone="danger"] .status-dot {
  background: var(--h-danger);
}

.status-transfer[data-tone="warning"] .status-dot {
  background: var(--h-warning);
}

@media (max-width: 760px) {
  .sidebar {
    width: 64px;
    padding: 10px 6px;
  }

  .brand {
    justify-content: center;
    padding: 4px 0 12px;
  }

  .brand-text,
  .nav-label {
    display: none;
  }

  .nav-item {
    justify-content: center;
    padding: 0;
  }

  .nav-indicator {
    transform: translateY(calc(var(--nav-index) * 44px + 16px));
  }

  .content {
    padding: 20px 20px 28px;
  }

  .statusbar {
    padding: 0 10px;
  }

  .status-button span:first-child {
    display: none;
  }
}
</style>
