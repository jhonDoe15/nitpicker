import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { HEAD_POLICY_ENV } from '../../../shared/head-policy.mts';
import { fieldOf } from '../../../shared/values/readers.mts';
import { PACKAGE_ROOT } from '../../../core/tooling/tool-resolution.mts';
import { parseArguments } from '../../typescript/adapters/quality-areas/arguments.mts';
import { runQualityAreaReport } from '../../typescript/adapters/quality-areas-runner.mts';
import { resolveHeadPolicy } from '../../typescript/adapters/dependency-graph/typed/head-policy-views.mts';

const originalPolicy = process.env[HEAD_POLICY_ENV];
const temporaryRoots: string[] = [];

afterEach(() => {
  if (originalPolicy === undefined) {
    Reflect.deleteProperty(process.env, HEAD_POLICY_ENV);
  } else {
    process.env[HEAD_POLICY_ENV] = originalPolicy;
  }
  for (const root of temporaryRoots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

const branchy = `export function classify(value) {
  if (value > 10) return 'big';
  if (value > 5) return 'medium';
  return value > 0 ? 'small' : 'none';
}
`;

const sources = {
  'src/main/features/grade/domain/classify.js': branchy,
  'src/main/features/grade/domain/classify-module.mjs': branchy,
  'src/main/features/grade/domain/classify-common.cjs': branchy,
  'src/main/features/grade/domain/classify.ts': branchy,
};

async function measuredFiles(config: Readonly<Record<string, unknown>>): Promise<unknown> {
  const parent = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-diff-')));
  temporaryRoots.push(parent);
  const root = path.join(parent, 'head');
  for (const [name, text] of Object.entries(sources)) {
    mkdirSync(path.dirname(path.join(root, name)), { recursive: true });
    writeFileSync(path.join(root, name), text);
  }
  const policyFile = path.join(parent, 'policy.json');
  writeFileSync(policyFile, JSON.stringify(resolveHeadPolicy(config)));
  process.env[HEAD_POLICY_ENV] = policyFile;
  const options = parseArguments(
    [
      '--analyzer-name',
      'crap',
      '--kind',
      'crap',
      '--project-root',
      root,
      '--policy-root',
      PACKAGE_ROOT,
      '--tool-root',
      PACKAGE_ROOT,
      '--snapshot',
      'head',
    ],
    process.env,
  );
  const { findings } = await runQualityAreaReport(options);
  const summary = findings.find(({ identity }) => identity === 'summary:files');
  return fieldOf(fieldOf(summary, 'metric'), 'value');
}

describe('CRAP report for a JavaScript project', () => {
  it('measures .js, .mjs, .cjs and .ts files', async () => {
    expect(await measuredFiles({ preset: 'javascript' })).toBe(4);
  });

  it('keeps reading only TypeScript files for the TypeScript preset', async () => {
    expect(await measuredFiles({})).toBe(1);
  });
});
