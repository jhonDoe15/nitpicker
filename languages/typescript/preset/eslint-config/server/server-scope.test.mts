import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { defaultResolvedLayout } from '../../layout.mts';
import { usePresetConfig } from '../../test-support/preset-config-import.mts';
import { lintFixture } from '../../failure-messages/test-support/typed/lint-fixture.mts';
import {
  booleanCastScopeConfigFor,
  isServerProject,
  serverScopeConfigFor,
  usesBrowserAppTool,
} from './server-scope.mts';

const { linterConfigFor } = usePresetConfig('boolean-casts');
const roots: string[] = [];

afterAll(() => {
  for (const root of roots) rmSync(root, { recursive: true, force: true });
});

function projectWith(manifest: object) {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-server-scope-'));
  roots.push(root);
  writeFileSync(path.join(root, 'package.json'), JSON.stringify(manifest));
  return root;
}

function ruleIdsFor(filename: string, code: string, browser = false) {
  return lintFixture({
    config: serverScopeConfigFor(defaultResolvedLayout, { browser }),
    filename,
    code,
  })
    .map(({ ruleId }) => ruleId)
    .filter((ruleId) => ruleId !== null);
}

const LOCAL_HOUR = 'export const hour = () => new Date().getHours();';
const UNCONVERTED_QUERY =
  "import { z } from 'zod';\nexport const list = (req) => z.object({ page: z.number() }).parse(req.query);";

describe('server scope', () => {
  it.each([
    [{ dependencies: { express: '^5.0.0' } }, true],
    [{ dependencies: { '@nestjs/core': '^11.0.0' } }, true],
    [{ peerDependencies: { fastify: '^5.0.0' } }, true],
    [{ dependencies: { hono: '^4.0.0', react: '^19.0.0' } }, true],
    [{ devDependencies: { express: '^5.0.0' } }, false],
    [{ dependencies: { react: '^19.0.0' } }, false],
    [{}, false],
  ])('treats %j as a server project: %s', (manifest, expected) => {
    expect(isServerProject(projectWith(manifest))).toBe(expected);
  });

  it('reports local time in production code of a server project', () => {
    expect(ruleIdsFor('src/clock.ts', LOCAL_HOUR)).toEqual(['nitpicker/no-local-time-zone']);
  });

  it('reports a number read from the query string in production code of a server project', () => {
    expect(ruleIdsFor('src/routes.ts', UNCONVERTED_QUERY)).toEqual([
      'nitpicker/no-uncoerced-request-input',
    ]);
    expect(ruleIdsFor('src/routes.test.ts', UNCONVERTED_QUERY)).toEqual([]);
  });

  it('leaves tests and test support out', () => {
    expect(ruleIdsFor('src/clock.test.ts', LOCAL_HOUR)).toEqual([]);
    expect(ruleIdsFor('src/test-support/clock.ts', LOCAL_HOUR)).toEqual([]);
  });

  it('leaves component files out when the project also has a browser framework', () => {
    expect(ruleIdsFor('src/view.tsx', LOCAL_HOUR, true)).toEqual([]);
    expect(ruleIdsFor('src/view.tsx', LOCAL_HOUR)).toEqual(['nitpicker/no-local-time-zone']);
    expect(ruleIdsFor('src/clock.ts', LOCAL_HOUR, true)).toEqual(['nitpicker/no-local-time-zone']);
  });
});

const ENV_FLAG =
  "import { z } from 'zod';\nexport const env = z.object({ DEBUG: z.coerce.boolean() }).parse(process.env);";

function castRuleIdsFor(filename: string, code: string, componentsOnly = false) {
  return lintFixture({
    config: booleanCastScopeConfigFor(defaultResolvedLayout, { componentsOnly }),
    filename,
    code,
  })
    .map(({ ruleId }) => ruleId)
    .filter((ruleId) => ruleId !== null);
}

describe('boolean cast scope', () => {
  it.each([
    [['next'], true],
    [['nuxt'], true],
    [['vite'], true],
    [['express'], false],
  ])('treats %j as a browser app tool: %s', (names, expected) => {
    expect(usesBrowserAppTool(names)).toBe(expected);
  });

  it('reports a boolean cast and no other request input in a browser app', () => {
    expect(castRuleIdsFor('src/env.ts', ENV_FLAG)).toEqual([
      'nitpicker/no-uncoerced-request-input',
    ]);
    expect(castRuleIdsFor('src/routes.ts', UNCONVERTED_QUERY)).toEqual([]);
    expect(castRuleIdsFor('src/env.test.ts', ENV_FLAG)).toEqual([]);
  });

  it('covers only component files where the server rules cover the rest', () => {
    expect(castRuleIdsFor('src/view.tsx', ENV_FLAG, true)).toEqual([
      'nitpicker/no-uncoerced-request-input',
    ]);
    expect(castRuleIdsFor('src/env.ts', ENV_FLAG, true)).toEqual([]);
  });
});

describe('preset wiring of the boolean cast check', () => {
  async function settingsFor(manifest: object) {
    const configs = await linterConfigFor({ root: projectWith(manifest) });
    return configs
      .map((entry) => entry.rules?.['nitpicker/no-uncoerced-request-input'])
      .filter((setting) => setting !== undefined);
  }

  it.each([
    [{ devDependencies: { vite: '^7.0.0' } }, [['error', { castsOnly: true }]]],
    [{ dependencies: { nuxt: '^4.0.0' } }, [['error', { castsOnly: true }]]],
    [{ dependencies: { react: '^19.0.0' } }, [['error', { castsOnly: true }]]],
    [{ dependencies: { express: '^5.0.0' } }, ['error']],
    [
      { dependencies: { express: '^5.0.0', react: '^19.0.0' } },
      ['error', ['error', { castsOnly: true }]],
    ],
    [{}, []],
  ])('configures %j', async (manifest, expected) => {
    expect(await settingsFor(manifest)).toEqual(expected);
  });
});
