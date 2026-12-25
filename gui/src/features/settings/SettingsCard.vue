<script setup lang="ts">
/**
 * Fluent 2 设置项卡片（参考 Argus 设置页 / fluent-components Card）：
 * 纯线条图标 + body1Strong 标题 + caption1 说明 + 右侧控件。
 * 每个设置项一张卡片（不再是多行塞入同一张卡 + 分隔线）。
 */
import { AppIcon } from "@ui";
import type { IconName } from "@ui";

defineProps<{ icon: IconName; title: string; desc?: string }>();
</script>

<template>
  <div
    class="flex flex-col gap-3 rounded-fluent-xl border border-neutral-stroke-2 bg-neutral-background-1 p-4"
  >
    <div class="flex flex-wrap items-center gap-4">
      <span class="flex shrink-0 items-center justify-center text-neutral-foreground-2">
        <AppIcon :name="icon" :size="24" />
      </span>
      <div class="flex min-w-[140px] flex-1 flex-col gap-0.5">
        <h3 class="f-body-1-strong m-0 text-neutral-foreground-1">{{ title }}</h3>
        <p v-if="desc" class="f-caption-1 m-0 text-neutral-foreground-2">{{ desc }}</p>
      </div>
      <div
        v-if="$slots.default"
        class="flex flex-wrap items-center gap-2 max-[760px]:w-full max-[760px]:justify-end"
      >
        <slot />
      </div>
    </div>
    <slot name="extra" />
  </div>
</template>
