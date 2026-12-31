import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { usePresetConfig } from '../../test-support/preset-config-import.mts';
import { lintFixture } from '../../failure-messages/test-support/harness.mts';
import { policyPart } from '../../test-support/policy-part.mts';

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

const EXPRESS = { express: '^5.0.0' };
const policyFor = async (manifest: object) => policyPart(['server'], { manifest });
const configs = {
  server: await policyFor({ dependencies: EXPRESS }),
  serverAndReact: await policyFor({ dependencies: { ...EXPRESS, react: '^19.0.0' } }),
  browserApp: await policyFor({ devDependencies: { vite: '^7.0.0' } }),
};

function ruleIdsFor(filename: string, code: string, config = configs.server) {
  return lintFixture({ config, filename, code })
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
  ])('treats %j as a server project: %s', async (manifest, expected) => {
    const rules = (await policyFor(manifest)).flatMap((entry) => Object.keys(entry.rules ?? {}));

    expect(rules.includes('nitpicker/no-local-time-zone')).toBe(expected);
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
    expect(ruleIdsFor('src/view.tsx', LOCAL_HOUR, configs.serverAndReact)).toEqual([]);
    expect(ruleIdsFor('src/view.tsx', LOCAL_HOUR)).toEqual(['nitpicker/no-local-time-zone']);
    expect(ruleIdsFor('src/clock.ts', LOCAL_HOUR, configs.serverAndReact)).toEqual([
      'nitpicker/no-local-time-zone',
    ]);
  });
});

const ENV_FLAG =
  "import { z } from 'zod';\nexport const env = z.object({ DEBUG: z.coerce.boolean() }).parse(process.env);";

describe('boolean cast scope', () => {
  it('reports a boolean cast and no other request input in a browser app', () => {
    const reported = (filename: string, code: string) =>
      ruleIdsFor(filename, code, configs.browserApp);

    expect(reported('src/env.ts', ENV_FLAG)).toEqual(['nitpicker/no-uncoerced-request-input']);
    expect(reported('src/routes.ts', UNCONVERTED_QUERY)).toEqual([]);
    expect(reported('src/env.test.ts', ENV_FLAG)).toEqual([]);
  });

  it('covers only casts in component files where the server rules cover the rest', () => {
    const reported = (filename: string, code: string) =>
      ruleIdsFor(filename, code, configs.serverAndReact);

    expect(reported('src/view.tsx', ENV_FLAG)).toEqual(['nitpicker/no-uncoerced-request-input']);
    expect(reported('src/view.tsx', UNCONVERTED_QUERY)).toEqual([]);
    expect(reported('src/env.ts', UNCONVERTED_QUERY)).toEqual([
      'nitpicker/no-uncoerced-request-input',
    ]);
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
    [{ dependencies: { next: '^16.0.0' } }, [['error', { castsOnly: true }]]],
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
