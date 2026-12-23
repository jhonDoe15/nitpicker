import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { temporaryTrees } from '../../test-support/temporary-trees.mts';
import { readCpdFindings } from '../../guards/cpd-duplicates.mts';
import { readDuplicateFindings, runJavaDuplicates } from '../metrics/java-duplicates.mts';

const trees = temporaryTrees('nitpicker-clone-shapes-');
afterEach(trees.cleanup);

const ROOT = 'src/main/java';
const METHODS = ['delete', 'get', 'put', 'list', 'head', 'copy'];

function decorator(name: string, delegated: (method: string) => string): string {
  const methods = METHODS.map(
    (method) => `  @Override
  public Reply${method} ${method}(Request${method} request) throws XError, YError {
    return inner.${delegated(method)}(request);
  }`,
  );
  return `package demo;
public abstract class ${name} implements Client {
  protected final Client inner;
${methods.join('\n')}
}
`;
}

function project(delegated: (method: string) => string) {
  const root = trees.tree({
    [`${ROOT}/demo/A.java`]: decorator('A', delegated),
    [`${ROOT}/demo/B.java`]: decorator('B', delegated),
  });
  const reportRoot = path.join(root, 'build/nitpicker');
  mkdirSync(reportRoot, { recursive: true });
  return { root, reportRoot };
}

function jscpdClones(delegated: (method: string) => string): number {
  const { root, reportRoot } = project(delegated);
  runJavaDuplicates(root, {
    reportRoot,
    manifest: { sourceRoots: [ROOT] },
    skippedFolders: [],
    analyzeGeneratedSources: false,
  });
  return readDuplicateFindings(reportRoot, { projectRoot: root }).filter(
    ({ rule }) => rule === 'duplicate-clone',
  ).length;
}

function cpdFindings(delegated: (method: string) => string): number {
  const { root, reportRoot } = project(delegated);
  const lines = 3 + METHODS.length * 4;
  const side = (name: string) =>
    `<file path="${path.join(root, ROOT, 'demo', name)}" line="2" endline="${String(lines)}"/>`;
  writeFileSync(
    path.join(reportRoot, 'cpd.xml'),
    `<?xml version="1.0"?><pmd-cpd><duplication lines="${String(lines - 1)}" tokens="150">` +
      `${side('A.java')}${side('B.java')}</duplication></pmd-cpd>`,
  );
  return readCpdFindings(reportRoot, { projectRoot: root, testRoots: [] }).length;
}

const SAME_NAME = (method: string): string => method;
const SLIP = (): string => 'get';

describe('Java clone shapes through both clone readers', () => {
  it('drops copied forwarding decorators', () => {
    expect([jscpdClones(SAME_NAME), cpdFindings(SAME_NAME)]).toEqual([0, 0]);
  });

  it('keeps decorators whose methods call another delegate method', () => {
    expect(jscpdClones(SLIP)).toBeGreaterThan(0);
    expect(cpdFindings(SLIP)).toBe(1);
  });
});
