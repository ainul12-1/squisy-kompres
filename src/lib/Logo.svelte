<script lang="ts">
  interface Props {
    size?: number;
    class?: string;
  }
  let { size = 36, class: className = "" }: Props = $props();
</script>

<img
  src="/logo.png"
  alt="Squish Logo"
  width={size}
  height={size}
  class="rounded-[22%] shadow-sm select-none object-cover {className}"
  draggable="false"
/>
