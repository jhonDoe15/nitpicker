import { describeEngineReplay } from './engine-replay.mts';

const effects = [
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
].join('\n');

describeEngineReplay({
  title: 'react-web-api rules handed to the engine',
  prefix: 'nitpicker-oxlint-react-web-api-engine-',
  compilerOptions: { types: [], lib: ['ES2022', 'DOM'], jsx: 'react-jsx' },
  files: { 'src/effects.tsx': effects },
  patterns: ['src/**/*.tsx'],
  families: ['react-web-api/'],
  stubRow: [
    'src/effects.tsx',
    'react-web-api/no-leaked-timeout',
    8,
    5,
    'reported by the stub engine',
    8,
    29,
  ],
  stubbedMatch: 'no-leaked-timeout',
  stubbedExpected: [
    'effects.tsx | 8 | 5 | 8 | 29 | react-web-api/no-leaked-timeout | reported by the stub engine.' +
      ' Keep the id and `return () => { clearTimeout(id); }` from the effect.',
  ],
  expectedRules: [
    'react-web-api/no-leaked-event-listener',
    'react-web-api/no-leaked-intersection-observer',
    'react-web-api/no-leaked-interval',
    'react-web-api/no-leaked-resize-observer',
    'react-web-api/no-leaked-timeout',
  ],
  environment: process.env,
  platform: process.platform,
});
