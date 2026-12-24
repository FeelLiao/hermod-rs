<script setup lang="ts">
import { MEmptyState } from "@m3ui-vue/m3ui-vue";

import type { IconName } from "../shared/icons";

defineProps<{ title: string; message?: string; icon?: IconName }>();
</script>

<template>
  <MEmptyState :title="title" :description="message">
    <template v-if="$slots.default" #actions>
      <slot />
    </template>
  </MEmptyState>
</template>
