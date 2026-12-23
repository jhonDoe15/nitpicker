import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { temporaryTrees } from '../../test-support/temporary-trees.mts';
import { readClassLimitFindings } from '../../adapters/size/class-limits.mts';

const trees = temporaryTrees('nitpicker-forwarders-');
afterEach(trees.cleanup);

function decorator(body: (index: number) => string): string {
  const methods = Array.from(
    { length: 4 },
    (_, index) => `  @Override
  public String m${String(index)}(String key) {
    ${body(index)}
  }`,
  );
  return `package demo;\n\n@Deprecated\npublic class A implements Client {\n${methods.join('\n')}\n}\n`;
}

function reported(source: string): number {
  const root = trees.tree({ 'src/A.java': source });
  writeFileSync(
    path.join(root, 'classes.json'),
    JSON.stringify({
      files: [],
      classes: [{ file: 'src/A.java', name: 'A', start: 3, kind: 'class', methods: 4, fields: 0 }],
    }),
  );
  const found = readClassLimitFindings(root, {
    thresholds: { classMethods: 3 },
    projectRoot: root,
  });
  return Array.isArray(found) ? found.length : -1;
}

describe('class-methods-limit and forwarding methods', () => {
  it('does not count pure forwarders', () => {
    expect(reported(decorator((index) => `return inner.m${String(index)}(key);`))).toBe(0);
  });

  it('counts methods that do more than forward', () => {
    expect(reported(decorator(() => 'return key.trim();'))).toBe(1);
  });
});
