import { rmSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { afterAll, afterEach, describe, expect, it, vi } from 'vitest';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { parseJson } from '../../../../../../shared/values/readers.mts';
import { hostedRun } from '../../oxlint-plan.mts';
import { createProject } from '../../test-support/oxlint-project.mts';
import { ownPolicyPlan } from './own-policy-plan.mts';

const SHIPPED_POLICY = fileURLToPath(
  new URL('../../../../preset/defaults/eslint.config.mts', import.meta.url),
);
const PATTERN = 'src/**/*.{ts,tsx}';

const react = createProject('nitpicker-own-plan-react-', {
  'package.json': JSON.stringify({ name: 'web', dependencies: { react: '19.0.0' } }),
  'src/view.tsx': 'export const View = () => <div />;\n',
});
const server = createProject('nitpicker-own-plan-server-', {
  'package.json': JSON.stringify({ name: 'api', dependencies: { express: '5.0.0' } }),
  'src/app.ts': 'export const port = 1;\n',
});

function environmentOf(root: string): Record<string, string> {
  return {
    NITPICKER_DIFF_ESLINT_POLICY_CONFIG: SHIPPED_POLICY,
    NITPICKER_DIFF_ESLINT_PROJECT_ROOT: root,
  };
}

function planOf(root: string): Promise<object> {
  const environment = { ...process.env, ...environmentOf(root) };
  return ownPolicyPlan({ root, patterns: [PATTERN], environment });
}

async function evaluatedPlanOf(root: string): Promise<unknown> {
  for (const [name, value] of Object.entries(environmentOf(root))) {
    vi.stubEnv(name, value);
  }
  const written: string[] = [];
  const sink = { write: (text: string) => written.push(text) };
  await hostedRun([root, PATTERN], { stdout: sink, stderr: sink });
  return parseJson(written.join(''));
}

afterEach(() => {
  vi.unstubAllEnvs();
});

afterAll(() => {
  for (const root of [react, server]) {
    rmSync(root, { recursive: true, force: true });
  }
});

describe.skipIf(findEngine(process.env) === undefined)("the plan of nitpicker's own policy", () => {
  it('is that of the package it is asked for, whichever came first', async () => {
    const [web, api] = [await planOf(react), await planOf(server)];

    expect(web).not.toEqual(api);
    expect([await planOf(server), await planOf(react)]).toEqual([api, web]);
  });

  it.each([
    ['a React package', react],
    ['a server', server],
  ])('is what ESLint makes of the same policy for %s', async (_, root) => {
    expect(await evaluatedPlanOf(root)).toEqual(await planOf(root));
  });
});
