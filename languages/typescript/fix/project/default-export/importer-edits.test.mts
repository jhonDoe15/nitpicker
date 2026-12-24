import { describe, expect, it } from 'vitest';
import { memoryProject } from '../test-support/program-project.mts';
import { importerEdits } from './importer-edits.mts';

function edited(importer: string, accepts: (name: string) => boolean = () => true) {
  const project = memoryProject({
    'src/greet.ts': 'export default function greet() {}\n',
    'src/use.ts': importer,
  });
  const request = { target: 'src/greet.ts', exportName: 'greet', accepts };
  const result = importerEdits(project, request);
  return result.declined ?? result.edits.map((edit) => ('text' in edit ? edit.text : edit));
}

describe('importerEdits', () => {
  it.each([
    ['a default import', "import greet from './greet';\n", ['{ greet }']],
    ['a renamed default import', "import hello from './greet';\n", ['{ greet as hello }']],
    ['a default type import', "import type greet from './greet';\n", ['type { greet }']],
    [
      'a default import beside names',
      "import greet, { other } from './greet';\n",
      ['{ greet, other }'],
    ],
    [
      'a type specifier',
      "import { type default as hello } from './greet';\n",
      ['type greet as hello'],
    ],
    ['a qualified name', "import * as ns from './greet';\nlet x: ns.default;\n", ['greet']],
    ['other members', "import * as ns from './greet';\nns.other();\n", []],
    ['a side effect import', "import './greet';\n", []],
    ['an empty import', "import {} from './greet';\n", []],
    ['a star re-export', "export * from './greet';\n", []],
    ['a dynamic import', "export const load = () => import('./greet');\n", []],
    ['an import type', "export type G = import('./greet').default;\n", []],
    ['a call without a text', 'declare const name: string;\nimport(name);\n', []],
  ])('edits %s', (_name, importer, texts) => {
    expect(edited(importer)).toEqual(texts);
  });

  it.each([
    [
      'a namespace beside the default',
      "import greet, * as ns from './greet';\n",
      'src/use.ts imports the default and a namespace in one statement',
    ],
    [
      'a namespace passed around',
      "import * as ns from './greet';\nexport const x = [ns, ns.default];\n",
      'src/use.ts passes the namespace import around',
    ],
    [
      'the default re-exported as default',
      "export { default } from './greet';\n",
      'src/use.ts re-exports the default export as its own default',
    ],
  ])('declines %s', (_name, importer, problem) => {
    expect(edited(importer)).toBe(problem);
  });

  it('declines an importer --fix does not cover', () => {
    expect(edited("import greet from './greet';\n", () => false)).toBe(
      'src/use.ts is outside the files --fix covers',
    );
  });
});
