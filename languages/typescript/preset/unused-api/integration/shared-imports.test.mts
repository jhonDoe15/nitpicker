import { describe, expect, it } from 'vitest';
import { withJavascriptOracle } from '../../../../../shared/engine/notices/javascript-oracle.mts';
import { analyzeFiles, summarize } from '../test-support/project.mts';

const API = `export function run(options: { a?: number; b?: number; c?: number; d?: number }) {
  return [options.a, options.b, options.c, options.d];
}
export default function main(options: { e?: number; f?: number }) { return [options.e, options.f]; }
`;

const FILES = {
  'src/one/api.ts': API,
  'src/two/api.ts': API,
  'src/two/deep/index.ts':
    "export { run, default } from '../api';\nexport { run as other } from '../../one/api';\n",
  'src/one/first.ts': "import { run } from './api';\nrun({ a: 1 });\n",
  'src/one/second.ts': "import { run as start } from './api';\nstart({ b: 1 });\n",
  'src/one/third.ts': "import main, { run } from './api';\nmain({ e: 1 });\nrun({ c: 1 });\n",
  'src/two/first.ts': "import { run } from './api';\nrun({ d: 1 });\n",
  'src/two/second.ts':
    "import begin, { other } from './deep';\nbegin({ f: 1 });\nother({ d: 1 });\n",
  'src/two/third.ts': "import { run } from './missing';\nrun({ a: 1 });\n",
};

const found = () =>
  summarize(analyzeFiles(FILES)).toSorted((left, right) => left.localeCompare(right));

describe('imports of the same module and name in many files', () => {
  it('count for the module each file names, as the compiler counts them', () => {
    const engine = found();

    expect(engine).toEqual([
      'unused-option src/one/api.ts main.f',
      'unused-option src/two/api.ts main.e',
      'unused-option src/two/api.ts run.a',
      'unused-option src/two/api.ts run.b',
      'unused-option src/two/api.ts run.c',
    ]);
    expect(engine).toEqual(withJavascriptOracle(found));
  });
});
