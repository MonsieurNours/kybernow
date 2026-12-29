<!--
  La DualSense dessinée, à nous : les signes et les places de ses commandes. `aim` : la commande dont on parle ;
  `onaim` : le pointeur est sur l'une d'elles.
-->
<script lang="ts">
  let { aim = null, onaim }: { aim?: string | null; onaim?: (key: string) => void } = $props()

  const BODY = 'M250 128C330 112 405 116 500 116S670 112 750 128C846 142 884 196 908 292C938 412 954 522 906 572C868 608 818 590 780 530C748 480 718 464 658 464H342C282 464 252 480 220 530C182 590 132 608 94 572C46 522 62 412 92 292C116 196 154 142 250 128Z'
  const TRIGGERS = [
    { key: 'l2', d: 'M176 100C184 44 214 26 256 26C300 26 322 50 326 98Z', x: 250 },
    { key: 'r2', d: 'M824 100C816 44 786 26 744 26C700 26 678 50 674 98Z', x: 750 },
  ]
  const SHOULDERS = [
    { key: 'l1', d: 'M156 142C190 108 270 98 346 104L342 124C272 118 204 124 164 156Z' },
    { key: 'r1', d: 'M844 142C810 108 730 98 654 104L658 124C728 118 796 124 836 156Z' },
  ]
  const CROSS = [
    { key: 'dpad_up', turn: 0 },
    { key: 'dpad_right', turn: 90 },
    { key: 'dpad_down', turn: 180 },
    { key: 'dpad_left', turn: -90 },
  ]
  const FACES = [
    { key: 'cross', x: 765, y: 306, d: 'M752 293l26 26m0-26l-26 26' },
    { key: 'circle', x: 831, y: 240, d: 'M816 240a15 15 0 1 0 30 0a15 15 0 1 0-30 0' },
    { key: 'square', x: 699, y: 240, d: 'M686 227h26v26h-26z' },
    { key: 'triangle', x: 765, y: 174, d: 'M765 158l16 27h-32z' },
  ]
  const STICKS = [
    { key: 'left_stick', x: 372 },
    { key: 'right_stick', x: 628 },
  ]
  /** Un stick répond pour ses quatre sens et pour son appui. */
  const on = (key: string) => aim === key || (key === 'left_stick' && (aim === 'l3' || !!aim?.startsWith('left_stick'))) || (key === 'right_stick' && (aim === 'r3' || !!aim?.startsWith('right_stick')))
  function over(e: PointerEvent) {
    const key = (e.target as Element).closest<SVGElement>('[data-b]')?.dataset.b
    if (key) onaim?.({ left_stick: 'left_stick_up', right_stick: 'r3' }[key] ?? key)
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<svg viewBox="0 0 1000 620" role="img" aria-label="DualSense" class:live={!!onaim} onpointerover={onaim && over}>
  {#each TRIGGERS as t (t.key)}<g data-b={t.key} class:on={on(t.key)}><path class="fill" d={t.d} /><text x={t.x} y="68" class="small">{t.key.toUpperCase()}</text></g>{/each}
  {#each SHOULDERS as s (s.key)}<g data-b={s.key} class:on={on(s.key)}><path class="deep outline" d={s.d} /></g>{/each}
  <path class="fill" d={BODY} />
  <g data-b="touchpad" class:on={on('touchpad')}><path class="deep" d="M398 142H602L590 268Q588 282 574 282H426Q412 282 410 268Z" /></g>
  <g data-b="create" class:on={on('create')}><rect class="deep" x="348" y="150" width="20" height="46" rx="10" /></g>
  <g data-b="options" class:on={on('options')}><rect class="deep" x="632" y="150" width="20" height="46" rx="10" /></g>
  <g data-b="ps" class:on={on('ps')}><circle class="deep" cx="500" cy="384" r="21" /></g>
  {#each CROSS as c (c.key)}<g data-b={c.key} class:on={on(c.key)}><path class="deep" transform="translate(235 240) rotate({c.turn})" d="M-20-66Q-20-74-12-74H12Q20-74 20-66V-34L0-14L-20-34Z" /></g>{/each}
  {#each FACES as f (f.key)}<g data-b={f.key} class:on={on(f.key)}><circle class="deep" cx={f.x} cy={f.y} r="32" /><path class="sign" d={f.d} /></g>{/each}
  {#each STICKS as s (s.key)}<g data-b={s.key} class:on={on(s.key)}><circle class="well" cx={s.x} cy="384" r="62" /><circle class="deep outline" cx={s.x} cy="384" r="42" /><circle class="ring" cx={s.x} cy="384" r="27" /></g>{/each}
</svg>

<style>
  svg {
    display: block;
    width: 100%;
    overflow: visible;
    font: 640 26px var(--kn-font-text);
  }
  .fill,
  .deep,
  .well {
    fill: var(--kn-surface);
    stroke: var(--kn-muted);
    stroke-width: 2;
    stroke-linejoin: round;
  }
  .fill,
  .outline {
    stroke-width: 2.5;
  }
  .deep {
    fill: var(--kn-relief);
  }
  .well {
    fill: var(--kn-band);
  }
  .ring {
    fill: none;
    stroke: var(--kn-muted);
    stroke-width: 1.5;
  }
  .sign {
    fill: none;
    stroke: var(--kn-text-second);
    stroke-width: 3.4;
  }
  text {
    text-anchor: middle;
    fill: var(--kn-text-second);
  }
  .small {
    font-size: 23px;
  }
  .on > :is(.fill, .deep) {
    fill: color-mix(in srgb, var(--kn-accent) 28%, var(--kn-surface));
    stroke: var(--kn-accent);
    stroke-width: 4.5;
  }
  .live [data-b] {
    cursor: pointer;
  }
</style>
