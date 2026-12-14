import { describeEngineReplay } from './engine-replay.mts';

const profile = [
  "import { useEffect, useState } from 'react';",
  'export function Profile({ id }: { id: string }) {',
  '  if (!id) {',
  '    return null;',
  '  }',
  '  const [name, setName] = useState(id);',
  '  useEffect(() => {',
  '    setName(id);',
  '  }, []);',
  '  return <p>{name}</p>;',
  '}',
].join('\n');

describeEngineReplay({
  title: 'react-hooks rules handed to the engine',
  prefix: 'nitpicker-oxlint-react-hooks-engine-',
  compilerOptions: { types: [], lib: ['ES2022', 'DOM'], jsx: 'react-jsx' },
  files: { 'src/profile.tsx': profile },
  patterns: ['src/**/*.tsx'],
  families: ['react-hooks/'],
  stubRow: [
    'src/profile.tsx',
    'react-hooks/exhaustive-deps',
    9,
    6,
    'reported by the stub engine',
    9,
    8,
  ],
  stubbedMatch: 'exhaustive-deps',
  stubbedExpected: [
    'profile.tsx | 9 | 6 | 9 | 8 | react-hooks/exhaustive-deps | reported by the stub engine.' +
      ' An exception fits only when a dependency is deliberately left out.',
  ],
  expectedRules: ['react-hooks/exhaustive-deps', 'react-hooks/rules-of-hooks'],
  environment: process.env,
  platform: process.platform,
});
