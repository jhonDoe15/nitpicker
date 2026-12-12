import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { removedAfterAll } from '../../../adapters/oxlint/test-support/engine-stub.mts';
import { createProject } from '../../../adapters/oxlint/test-support/oxlint-project.mts';
import { readHeadPolicy } from '../../../adapters/typed/head-policy.mts';
import type { EngineLinted } from './engine-lint.mts';
import { lintPolicy } from './policy-lint.mts';

type Route = { eslint?: { engine: string }; linted?: EngineLinted };

function routesOf(route: Route) {
  return {
    engine: () => Promise.resolve(route.linted),
    headPolicy: () => {
      const policy = readHeadPolicy();
      return {
        ...policy,
        tools: { ...policy.tools, eslint: { ...policy.tools.eslint, ...route.eslint } },
      };
    },
  };
}

const policyRoot = path.resolve(import.meta.dirname, '../../../../..');
const root = createProject('coding-standards-routes-', {
  'src/a.ts': 'export const = ;\n',
  'src/b.ts': 'export const b = 1;\n',
});
removedAfterAll(root);
const files = ['src/a.ts', 'src/b.ts'].map((file) => path.join(root, file));
const engineResult = { filePath: files[1] ?? '', messages: [] };

async function linted(route: Route): Promise<readonly [string, boolean][]> {
  const results = await lintPolicy({
    root,
    policyRoot,
    files,
    environment: {},
    nativeFrom: Infinity,
    routes: routesOf(route),
  });
  return results.map(({ filePath, messages }) => [
    path.relative(root, filePath),
    messages.some((message) => message.fatal === true),
  ]);
}

describe('the route a coding-standards lint takes', () => {
  it('lints with ESLint when the head policy asks for it', async () => {
    const route = {
      eslint: { engine: 'eslint' },
      linted: { results: [engineResult], unparsed: [] },
    };

    expect(await linted(route)).toEqual([
      ['src/a.ts', true],
      ['src/b.ts', false],
    ]);
  });

  it('keeps the engine results and marks the files the engine could not parse as unparsed', async () => {
    const route = { linted: { results: [engineResult], unparsed: [files[0] ?? ''] } };

    expect(await linted(route)).toEqual([
      ['src/a.ts', true],
      ['src/b.ts', false],
    ]);
  });

  it("reports the parser's own error for a file the engine could not parse, like ESLint does", async () => {
    const policy = { files, environment: {}, nativeFrom: Infinity, root, policyRoot };
    const fromEslint = await lintPolicy({
      ...policy,
      routes: routesOf({ eslint: { engine: 'eslint' } }),
    });
    const fromParser = await lintPolicy({
      ...policy,
      routes: routesOf({ linted: { results: [engineResult], unparsed: [files[0] ?? ''] } }),
    });

    expect(fromParser).toEqual(fromEslint);
    expect(fromParser[0]?.messages[0]?.message).toBe(
      'Parsing error: Variable declaration expected.',
    );
  });

  it('lints a file with ESLint when the engine refused it but the parser accepts it', async () => {
    const route = { linted: { results: [], unparsed: [files[1] ?? ''] } };

    expect(await linted(route)).toEqual([['src/b.ts', false]]);
  });

  it('keeps the engine results alone when it parsed every file', async () => {
    const route = { linted: { results: [engineResult], unparsed: [] } };

    expect(await linted(route)).toEqual([['src/b.ts', false]]);
  });

  it('lints nothing when no file is given', async () => {
    const results = await lintPolicy({
      root,
      policyRoot,
      files: [],
      environment: {},
      routes: routesOf({ eslint: { engine: 'eslint' } }),
    });

    expect(results).toEqual([]);
  });

  it('lints without the engine when the engine does not run', async () => {
    expect(await linted({})).toEqual([
      ['src/a.ts', true],
      ['src/b.ts', false],
    ]);
  });
});
