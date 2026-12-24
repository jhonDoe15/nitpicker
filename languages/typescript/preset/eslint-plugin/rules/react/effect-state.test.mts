import { createReactRuleTester, filename } from './test-support/tester.mts';
import { rule as noDerivedState } from './react-no-effect-derived-state.mts';
import { rule as noDataFetching } from './react-no-effect-data-fetching.mts';

const tester = createReactRuleTester();

function inPanel(body: string) {
  return `import { useEffect, useState } from 'react';
export function Panel({ id }) {
  const [name, setName] = useState('');
  ${body}
  return <div>{name}</div>;
}`;
}

tester.run('react-no-effect-derived-state with setters declared in other ways', noDerivedState, {
  valid: [
    'let tuple; const setOther = tuple[1]; useEffect(() => { setOther(id); }, [id]);',
    'const setOther = missing[1]; useEffect(() => { setOther(id); }, [id]);',
    'let setOther; useEffect(() => { setOther(id); }, [id]);',
    'useEffect(() => { setTimeout(() => { setName(id); }, 10); }, [id]);',
  ]
    .map((body) => ({ filename, code: inPanel(body) }))
    .concat({
      filename,
      code: "import { useState } from 'react'; const [name, setName] = useState(''); setName(name);",
    }),
  invalid: [
    'useEffect(() => { setName(); }, [id]);',
    'useEffect(() => { function sync() { setName(id); } sync(); }, [id]);',
  ].map((body) => ({
    filename,
    code: inPanel(body),
    errors: [{ messageId: 'derivedState' }],
  })),
});

const chained = Array.from(
  { length: 9 },
  (_, at) => `const f${String(at)} = () => { f${String(at + 1)}(); }; f${String(at)}();`,
);
const nested = chained.reduceRight((inner, outer) =>
  outer.replace(/\(\); \};/u, `(); ${inner} };`),
);

tester.run('react-no-effect-data-fetching through long call chains', noDataFetching, {
  valid: [{ filename, code: inPanel(`useEffect(() => { ${nested} }, [id]);`) }],
  invalid: [],
});
