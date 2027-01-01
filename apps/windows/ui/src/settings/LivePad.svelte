<!-- La manette branchée, dessinée : chaque touche s'allume, les sticks et les gâchettes suivent (docs/refonte-0.90, `manetteH`). -->
<script lang="ts">
  let { sony, down, sticks, triggers }: { sony: boolean; down: string[]; sticks: [number, number, number, number]; triggers: [number, number] } = $props()

  const BODY = 'M250 128C330 112 405 116 500 116S670 112 750 128C846 142 884 196 908 292C938 412 954 522 906 572C868 608 818 590 780 530C748 480 718 464 658 464H342C282 464 252 480 220 530C182 590 132 608 94 572C46 522 62 412 92 292C116 196 154 142 250 128Z'
  const TRIGGERS = [
    { d: 'M176 100C184 44 214 26 256 26C300 26 322 50 326 98Z', x: 250, name: ['L2', 'LT'] },
    { d: 'M824 100C816 44 786 26 744 26C700 26 678 50 674 98Z', x: 750, name: ['R2', 'RT'] },
  ]
  const FACES = [
    { key: 'a', letter: 'A', x: 765, y: 306, d: 'M752 293l26 26m0-26l-26 26' },
    { key: 'b', letter: 'B', x: 831, y: 240, d: 'M816 240a15 15 0 1 0 30 0a15 15 0 1 0-30 0' },
    { key: 'x', letter: 'X', x: 699, y: 240, d: 'M686 227h26v26h-26z' },
    { key: 'y', letter: 'Y', x: 765, y: 174, d: 'M765 158l16 27h-32z' },
  ]
  const CROSS = [['up', 0], ['right', 90], ['down', 180], ['left', -90]] as const
  /** Sur une Xbox, le stick gauche et la croix échangent leurs places. */
  const left = $derived(sony ? [372, 384] : [235, 240])
  const dpad = $derived(sony ? [235, 240] : [372, 384])
  const on = (k: string) => down.includes(k)
  const id = Math.random().toString(36).slice(2, 7)
</script>

<svg viewBox="0 0 1000 620" role="img" aria-label={sony ? 'DualSense' : 'Xbox'}>
  {#each TRIGGERS as t, i (i)}
    <path class="part" d={t.d} /><clipPath id="g-{id}-{i}"><path d={t.d} /></clipPath>
    <rect class="level" x={t.x - 110} y={102 - 82 * Math.max(0, triggers[i])} width="220" height="82" clip-path="url(#g-{id}-{i})" /><text class="t" class:full={triggers[i] > 0.02} x={t.x} y="68">{t.name[sony ? 0 : 1]}</text>
  {/each}
  <path class="part deep" class:on={on('l1')} d="M156 142C190 108 270 98 346 104L342 124C272 118 204 124 164 156Z" />
  <path class="part deep" class:on={on('r1')} d="M844 142C810 108 730 98 654 104L658 124C728 118 796 124 836 156Z" />
  <path class="part" d={BODY} />
  {#if sony}<path class="part deep thin pave" class:on={on('pad')} d="M398 142H602L590 268Q588 282 574 282H426Q412 282 410 268Z" />{:else}<rect class="part deep thin" x="474" y="292" width="52" height="24" rx="12" />{/if}
  <rect class="part deep thin" class:on={on('back')} x={sony ? 348 : 424} y={sony ? 150 : 232} width={sony ? 20 : 34} height={sony ? 46 : 34} rx={sony ? 10 : 17} />
  <rect class="part deep thin" class:on={on('start')} x={sony ? 632 : 542} y={sony ? 150 : 232} width={sony ? 20 : 34} height={sony ? 46 : 34} rx={sony ? 10 : 17} />
  <circle class="part deep thin" class:on={on('guide')} cx="500" cy={sony ? 384 : 184} r={sony ? 21 : 28} />
  {#each CROSS as [k, turn] (k)}<path class="part deep thin" class:on={on(k)} transform="translate({dpad[0]} {dpad[1]}) rotate({turn})" d="M-20-66Q-20-74-12-74H12Q20-74 20-66V-34L0-14L-20-34Z" />{/each}
  {#each FACES as f (f.key)}
    <g class:lit={on(f.key)}><circle class="part deep thin" class:on={on(f.key)} cx={f.x} cy={f.y} r="32" />{#if sony}<path class="sign" d={f.d} />{:else}<text x={f.x} y={f.y + 10}>{f.letter}</text>{/if}</g>
  {/each}
  {#each [{ k: 'ls', at: left, x: sticks[0], y: sticks[1] }, { k: 'rs', at: [628, 384], x: sticks[2], y: sticks[3] }] as s (s.k)}
    <circle class="well" cx={s.at[0]} cy={s.at[1]} r="62" />
    <g style:transform="translate({s.x * 30}px, {s.y * 30}px)"><circle class="part deep" class:on={on(s.k)} cx={s.at[0]} cy={s.at[1]} r="42" /><circle class="inner" cx={s.at[0]} cy={s.at[1]} r="27" /></g>
  {/each}
</svg>

<style>
  svg {
    display: block;
    width: 330px;
    flex: none;
    overflow: visible;
    font: 640 26px var(--kn-font-text);
  }
  .part,
  .sign,
  .inner {
    fill: var(--kn-surface);
    stroke: var(--kn-muted);
    stroke-width: 2.5;
    stroke-linejoin: round;
  }
  .deep {
    fill: var(--kn-relief);
  }
  .thin {
    stroke-width: 2;
  }
  .sign,
  .inner {
    fill: none;
  }
  .sign {
    stroke: var(--kn-text-second);
    stroke-width: 3.4;
  }
  .inner {
    stroke-width: 1.5;
  }
  .well {
    fill: var(--kn-band);
    stroke: var(--kn-muted);
    stroke-width: 2;
  }
  .level,
  .part.on {
    fill: var(--kn-fill);
    stroke: var(--kn-fill);
  }
  /* Grand : son bord suffit. */
  .pave.on {
    fill: var(--kn-relief);
    stroke: var(--kn-accent);
    stroke-width: 4;
  }
  .level {
    stroke: none;
  }
  text {
    text-anchor: middle;
    fill: var(--kn-text-second);
  }
  .t {
    font-size: 23px;
  }
  .full {
    fill: var(--kn-on-fill);
  }
  .lit .sign {
    stroke: var(--kn-on-fill);
  }
  .lit text {
    fill: var(--kn-on-fill);
  }
</style>
