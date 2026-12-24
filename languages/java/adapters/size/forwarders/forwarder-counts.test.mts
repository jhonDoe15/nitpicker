import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { RULE_IDS } from '../../../../../shared/policy.mts';
import { readJavaFileLimitFindings } from '../../metrics/java-structure.mts';

const FOLDER = 'src/main/java/demo';
const manifest = { sourceRoots: ['src/main/java'], testSourceRoots: ['src/test/java'] };

function forwarder(name: string, called: string): string {
  return `  @Override\n  public void ${name}(int a) {\n    inner.${called}(a);\n  }\n`;
}

function decorator(body: string): string {
  return `class D implements Client {\n${body}}\n`;
}

describe('Java file limit of forwarding decorators', () => {
  let projectRoot = '';

  beforeEach(() => {
    projectRoot = mkdtempSync(path.join(tmpdir(), 'nitpicker-java-forwarders-'));
    mkdirSync(path.join(projectRoot, FOLDER), { recursive: true });
  });

  afterEach(() => {
    rmSync(projectRoot, { recursive: true, force: true });
  });

  it('leaves pure forwarding methods out of the file line count', () => {
    writeFileSync(
      path.join(projectRoot, FOLDER, 'Pure.java'),
      decorator(forwarder('a', 'a') + forwarder('b', 'b')),
    );
    writeFileSync(
      path.join(projectRoot, FOLDER, 'Slip.java'),
      decorator(forwarder('a', 'b') + forwarder('b', 'a')),
    );

    const found = readJavaFileLimitFindings(projectRoot, {
      manifest,
      kotlin: false,
      policy: { thresholds: { fileLines: 6 } },
    }).map(({ rule, path: findingPath }) => [rule, findingPath]);

    expect(found).toEqual([[RULE_IDS.fileLines, `${FOLDER}/Slip.java`]]);
  });
});
