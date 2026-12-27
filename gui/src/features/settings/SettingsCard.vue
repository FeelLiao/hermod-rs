<script setup lang="ts">
import { ref, useId } from "vue";
import { AppIcon, type IconName } from "@ui";
import OptionLabel from '@/ui/shared/OptionLabel.vue';

defineProps<{ icon: IconName; title: string; desc?: string }>();
const open = ref(false);
const detailsId = useId();
</script>

<template>
  <div class="md-setting min-w-0 rounded-fluent-xl border border-neutral-stroke-2 bg-neutral-background-1">
    <component
      :is="$slots.details ? 'button' : 'div'"
      :type="$slots.details ? 'button' : undefined"
      :aria-expanded="$slots.details ? open : undefined"
      :aria-controls="$slots.details ? detailsId : undefined"
      class="grid min-h-16 w-full grid-cols-[minmax(0,1fr)_auto] items-center gap-x-4 gap-y-3 rounded-fluent-xl px-4 py-3 text-left text-neutral-foreground-1"
      :class="$slots.details && 'cursor-pointer transition-colors duration-fluent-faster hover:bg-subtle-background-hover active:bg-subtle-background-pressed'"
      @click="$slots.details && (open = !open)"
    >
      <OptionLabel :icon="icon" :title="title" :desc="desc" />
      <AppIcon
        v-if="$slots.details" name="chevron-down"
        class="transition-transform duration-fluent-normal ease-fluent-decelerate-max"
        :class="open && 'rotate-180'"
      />
      <div v-else class="min-w-0 justify-self-end @max-sm:col-span-full @max-sm:w-full">
        <slot />
      </div>
    </component>
    <div
      v-if="$slots.details" :id="detailsId" :inert="!open"
      class="grid transition-[grid-template-rows,opacity] duration-fluent-normal ease-fluent-decelerate-max"
      :class="open ? 'grid-rows-[1fr] opacity-100' : 'grid-rows-[0fr] opacity-0'"
    >
      <div class="min-h-0 overflow-hidden">
        <div class="border-t border-neutral-stroke-2 px-4 py-4 @lg:pl-13">
          <slot name="details" />
        </div>
      </div>
    </div>
  </div>
</template>
