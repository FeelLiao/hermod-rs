<script setup lang="ts">
import { settingsStore } from "@/stores/settings";
import { computed } from "vue";
import { useI18n } from "vue-i18n";

import { AppBadge, AppButton, AppCard, AppIcon, AppPageHeader, toast } from "@ui";
import { appStore } from "@/stores/app";
import aboutIcon from "@/assets/icon-128.png";

const { t } = useI18n();

const repository = "https://github.com/FeelLiao/hermod-rs";
const dataDirectory = computed(() => appStore.dataDirectory ?? "");

const versionText = computed(() => (appStore.version ? `v${appStore.version}` : "—"));
const platformLabel = computed(() =>
  appStore.platform === "android" ? t("about.platformAndroid") : t("about.platformWindows"),
);

async function copyValue(value: string): Promise<void> {
  if (!value) return;
  try {
    await navigator.clipboard.writeText(value);
    toast.success(t("common.copied"));
  } catch {
    toast.error(t("common.copyFailed"));
  }
}
</script>

<template>
  <section class="h-page h-page--medium">
    <AppPageHeader :title="t('nav.about')" divider />

    <AppCard>
      <div class="flex items-center gap-4">
        <img :src="aboutIcon" alt="" width="56" height="56" class="h-14 w-14 shrink-0" draggable="false" />
        <div class="flex min-w-0 flex-col gap-1">
          <div class="flex flex-wrap items-center gap-2">
            <span class="f-subtitle-1 text-neutral-foreground-1">Hermod</span>
            <AppBadge tone="neutral">{{ versionText }}</AppBadge>
          </div>
          <p class="f-body-1 m-0 text-neutral-foreground-2">{{ t("app.slogan") }}</p>
        </div>
      </div>
    </AppCard>

    <AppCard :title="t('about.appInfo')">
      <dl class="f-body-1 m-0 grid grid-cols-[min(38%,140px)_minmax(0,1fr)] items-center gap-x-4 gap-y-3">
        <dt class="text-neutral-foreground-2">{{ t("about.version") }}</dt>
        <dd class="m-0 font-medium text-neutral-foreground-1">{{ versionText }}</dd>
        <dt class="text-neutral-foreground-2">{{ t("about.platform") }}</dt>
        <dd class="m-0 font-medium text-neutral-foreground-1">{{ platformLabel }}</dd>
        <dt class="text-neutral-foreground-2">{{ t("about.license") }}</dt>
        <dd class="m-0 font-medium text-neutral-foreground-1">{{ t("about.licenseMit") }}</dd>
        <dt class="text-neutral-foreground-2">{{ t("about.dataDirectory") }}</dt>
        <dd v-if="appStore.platform === 'android'" class="m-0">{{ t('mobile.privateStorage') }}</dd>
        <dd v-else-if="dataDirectory" class="m-0 flex min-w-0 items-center gap-1.5">
          <span class="h-mono text-caption-1 min-w-0 select-all break-all text-neutral-foreground-1">
            {{ dataDirectory }}
          </span>
          <button
            type="button"
            class="h-icon-btn"
            :aria-label="t('common.copy') + ' ' + t('about.dataDirectory')"
            :title="t('common.copy')"
            @click="copyValue(dataDirectory)"
          >
            <AppIcon name="copy" :size="16" />
          </button>
        </dd>
        <dd v-else>{{ t('shell.unavailable') }}</dd>
      </dl>
    </AppCard>

    <AppCard v-if="settingsStore.settings?.hideNetwork === false" :title="t(appStore.platform === 'windows' ? 'shell.windowsId' : 'about.device')">
      <div class="flex min-w-0 items-center gap-2">
        <span class="h-mono text-caption-1 min-w-0 flex-1 select-all break-all text-neutral-foreground-1">
          {{ appStore.deviceId || t('shell.unavailable') }}
        </span>
        <AppButton
          variant="secondary"
          :disabled="!appStore.deviceId"
          @click="copyValue(appStore.deviceId ?? '')"
        >
          <AppIcon name="copy" :size="16" />
          {{ t("common.copy") }}
        </AppButton>
      </div>
    </AppCard>

    <AppCard :title="t('about.project')">
      <div class="flex min-w-0 items-center gap-2">
        <span class="h-mono text-caption-1 min-w-0 flex-1 select-all break-all text-neutral-foreground-1">
          {{ repository }}
        </span>
        <AppButton variant="secondary" @click="copyValue(repository)">
          <AppIcon name="copy" :size="16" />
          {{ t("common.copy") }}
        </AppButton>
      </div>
    </AppCard>
  </section>
</template>
