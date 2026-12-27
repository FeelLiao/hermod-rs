<script setup lang="ts">
import { MProgressBar } from "@m3ui-vue/m3ui-vue";

const props = defineProps<{ value?: number | null; tone?: "accent" | "success" | "danger" }>();
</script>

<template>
  <MProgressBar
    :indeterminate="props.value == null"
    :value="props.value ?? undefined"
    :hide-label="true"
    :color="props.tone === 'danger' ? 'error' : 'primary'"
    variant="wavy"
    :thickness="6"
  />
</template>
