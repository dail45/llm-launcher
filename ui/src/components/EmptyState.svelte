<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon, { type IconName } from './Icon.svelte'

  let {
    icon,
    title,
    description = '',
    action,
  }: {
    icon?: IconName
    title: string
    description?: string
    action?: Snippet
  } = $props()
</script>

<div class="card empty-box">
  {#if icon}
    <div class="ic-ring"><Icon name={icon} size={24} /></div>
  {/if}
  <div class="title">{title}</div>
  {#if description}<div class="desc small muted">{description}</div>{/if}
  {#if action}<div class="acts row">{@render action()}</div>{/if}
</div>

<style>
  .empty-box {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    padding: 36px 20px;
    gap: 8px;
  }
  .ic-ring {
    width: 48px;
    height: 48px;
    border-radius: 50%;
    background: var(--bg3);
    border: 1px solid var(--line);
    color: var(--fg2);
    display: flex;
    align-items: center;
    justify-content: center;
    margin-bottom: 4px;
  }
  .title { font-size: 15px; font-weight: 600; color: var(--fg); }
  .desc { max-width: 440px; line-height: 1.5; }
  .acts { justify-content: center; margin-top: 8px; }
</style>
