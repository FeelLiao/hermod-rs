<script setup lang="ts">
import { useRoute } from 'vue-router';
import { useI18n } from 'vue-i18n';
import Icon from '../shared/Icon.vue';
const route = useRoute();
const { t } = useI18n();
defineProps<{ title: string; description?: string; divider?: boolean }>();
</script>

<template>
  <header class="md-heading">
    <router-link v-if="['/about','/diagnostics'].includes(route.path)" to="/settings" replace class="md-return" :aria-label="t('nav.settings')">
      <Icon name="chevron-right" :size="24" class="rotate-180 rtl:rotate-0" />
    </router-link>
    <h1>{{ title }}</h1>
    <div v-if="$slots.actions" class="flex max-w-full flex-wrap items-center gap-2"><slot name="actions" /></div>
    <p v-if="description" class="basis-full text-sm text-neutral-foreground-2">{{ description }}</p>
  </header>
</template>
