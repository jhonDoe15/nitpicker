import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { temporaryTrees } from '../../../test-support/temporary-trees.mts';
import { withoutBackReferences } from './back-references.mts';
import { droppedByEngine } from './engine-back-references.mts';

const trees = temporaryTrees('nitpicker-back-references-');
afterEach(trees.cleanup);

const engine = findEngine(process.env);
const RULE = '@Entity class Rule {\n  @ManyToOne\n  private Owner owner;\n}\n';
const OWNER = '@Entity class Owner {\n  @OneToMany(mappedBy = "owner")\n  List<Rule> rules;\n}\n';

function model(): { root: string; files: string[] } {
  const root = trees.tree({ 'Rule.java': RULE, 'Owner.java': OWNER });
  return { root, files: ['Rule.java', 'Owner.java'].map((name) => path.join(root, name)) };
}

describe('droppedByEngine', () => {
  it.skipIf(engine === undefined)('names the findings on a back reference', () => {
    const { files } = model();
    const [rule = '', owner = ''] = files;

    const asked = [
      { file: owner, line: 2 },
      { file: rule, line: 2 },
      { file: rule, line: 99 },
    ];

    expect(droppedByEngine(files, asked)).toEqual(new Set([1]));
  });

  it.skipIf(engine === undefined)('leaves a source that is not UTF-8 to Node', () => {
    const { root, files } = model();
    const latin = path.join(root, 'Latin.java');
    writeFileSync(latin, Uint8Array.from([0x2f, 0x2f, 0xe9]));

    expect(droppedByEngine([...files, latin], [])).toBeUndefined();
  });

  it('knows nothing without an engine', () => {
    const { files } = model();

    const off = { environment: { NITPICKER_ENGINE: 'off' } };

    expect(droppedByEngine(files, [], off)).toBeUndefined();
  });
});

describe('findings that cannot be back references', () => {
  it('are handed back without reading any source', () => {
    const other = { tool: 'pmd', rule: 'UnusedLocalVariable', path: 'Rule.java' };

    expect(withoutBackReferences([other], { projectRoot: '/missing', sourceRoots: ['.'] })).toEqual(
      [other],
    );
  });
});

describe('white space and escapes as JavaScript reads them', () => {
  const files = (service: string): { root: string } => ({
    root: trees.tree({ 'Rule.java': RULE, 'Owner.java': OWNER, 'Service.java': service }),
  });

  it.skipIf(engine === undefined).each([
    ['a byte order mark after join', 'class S { String q = "join\uFEFFRule r"; }'],
    ['a next line character after from', 'class S { String q = "select r from\u0085Rule r"; }'],
    ['an escaped line separator', 'class S { String q = "a\\\u2028 from Rule r"; }'],
  ])('agrees with Node on %s', (_name, service) => {
    const { root } = files(service);
    const sources = ['Rule.java', 'Owner.java', 'Service.java'].map((name) =>
      path.join(root, name),
    );
    const finding = {
      tool: 'pmd',
      rule: 'JpaLazyFetching',
      path: 'Rule.java',
      location: { line: 2 },
    };
    const options = { projectRoot: root, sourceRoots: ['.'] };

    const byNode = withoutBackReferences([finding], {
      ...options,
      engine: { environment: { NITPICKER_ENGINE: 'off' } },
    });

    expect(droppedByEngine(sources, [{ file: sources[0] ?? '', line: 2 }])).toEqual(
      new Set(byNode.length === 0 ? [0] : []),
    );
  });
});
