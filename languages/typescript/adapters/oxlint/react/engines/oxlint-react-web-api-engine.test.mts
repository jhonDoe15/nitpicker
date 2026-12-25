import { expect, it } from 'vitest';
import { engineReplay } from '../engine-replay/test-support/engine-replay.mts';

const replay = engineReplay(
  {
    file: 'src/effects.tsx',
    source: [
      "import { useEffect } from 'react';",
      'declare const target: HTMLElement;',
      'export function Watch({ onChange }: { onChange: () => void }) {',
      '  useEffect(() => {',
      "    window.addEventListener('resize', onChange);",
      "    target.addEventListener('click', () => {});",
      '    const tick = setInterval(onChange, 1000);',
      '    setTimeout(onChange, 10);',
      '    const sized = new ResizeObserver(onChange);',
      '    sized.observe(target);',
      '    const seen = new IntersectionObserver(onChange);',
      '    seen.observe(target);',
      '    return () => {',
      '      clearTimeout(tick);',
      '    };',
      '  }, [onChange]);',
      '  return null;',
      '}',
    ],
    stub: ['react-web-api/no-leaked-timeout', 8, 5, 8, 29],
  },
  process.env,
);

it.skipIf(replay.withoutShell)(
  'reports what the engine found for the react-web-api rules, with the hint',
  () => {
    expect(replay.stubbed).toEqual([
      'effects.tsx | 8 | 5 | 8 | 29 | react-web-api/no-leaked-timeout | reported by the stub engine.' +
        ' Keep the id and `return () => { clearTimeout(id); }` from the effect.',
    ]);
  },
);

it.skipIf(replay.withoutEngine)(
  'gets the same react-web-api report, hints included, from the engine as from the rules themselves',
  () => {
    expect(replay.fromEngine).toEqual(replay.fromRules);
    expect(replay.ruleIds).toEqual([
      'react-web-api/no-leaked-event-listener',
      'react-web-api/no-leaked-intersection-observer',
      'react-web-api/no-leaked-interval',
      'react-web-api/no-leaked-resize-observer',
      'react-web-api/no-leaked-timeout',
    ]);
  },
);
