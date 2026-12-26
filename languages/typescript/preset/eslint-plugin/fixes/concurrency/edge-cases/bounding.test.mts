import { rule } from '../../../rules/concurrency/unbounded-fan-out.mts';
import { cleanupAfterAll, typedProject } from '../test-support/typed-project.mts';

const ESM = { type: 'module', dependencies: { 'p-map': '^7.0.0' } };
const project = typedProject('p-map-edges-', ESM);
cleanupAfterAll([project]);

const code = (body: string) =>
  `export async function f<T extends string | number>(ids: T[]) { ${body} }`;

project.tester.run('unbounded-fan-out: mapping items of a generic union', rule, {
  valid: [],
  invalid: [
    project.typed(code('return Promise.all([...ids].map((id) => fetch(String(id))));'), [
      {
        messageId: 'unbounded',
        suggestions: [
          {
            messageId: 'usePMap',
            output: `import pMap from 'p-map';\n${code('return pMap([...ids], (id) => fetch(String(id)), { concurrency: 8 });')}`,
          },
        ],
      },
    ]),
  ],
});
