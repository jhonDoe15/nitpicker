import { expect, it } from 'vitest';
import { engineReplay } from '../engine-replay/test-support/engine-replay.mts';

const replay = engineReplay(
  {
    file: 'src/profile.tsx',
    source: [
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
    ],
    stub: ['react-hooks/exhaustive-deps', 9, 6, 9, 8],
  },
  process.env,
);

it.skipIf(replay.withoutShell)(
  'reports what the engine found for the react-hooks rules, with the hint',
  () => {
    expect(replay.stubbed).toEqual([
      'profile.tsx | 9 | 6 | 9 | 8 | react-hooks/exhaustive-deps | reported by the stub engine.' +
        ' An exception fits only when a dependency is deliberately left out.',
    ]);
  },
);

it.skipIf(replay.withoutEngine)(
  'gets the same react-hooks report, hints included, from the engine as from the rules themselves',
  () => {
    expect(replay.fromEngine).toEqual(replay.fromRules);
    expect(replay.ruleIds).toEqual(['react-hooks/exhaustive-deps', 'react-hooks/rules-of-hooks']);
  },
);
