import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import {
  explainedError,
  troubleshootingUrl,
  withTroubleshooting,
} from '../../../../shared/messages/troubleshooting.mts';
import { fieldOf, fieldsOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import { PEER_TOOLS, withTypeScriptHint } from './tool-failure-hint.mts';

const hinted = (error: unknown) => withTypeScriptHint(error).message;

const manifest: unknown = parseJson(
  readFileSync(new URL('../../../../package.json', import.meta.url), 'utf8'),
);

describe('withTypeScriptHint', () => {
  it('says how to generate a tsconfig that a framework has yet to write', () => {
    for (const file of ['.svelte-kit/tsconfig.json', '../../.nuxt/tsconfig.json']) {
      expect(hinted(new Error(`error TS5083: Cannot read file '${file}'.`))).toContain(
        'run "svelte-kit sync" or "nuxt prepare"',
      );
    }
    expect(hinted(new Error("Cannot read file 'tsconfig.base.json'."))).not.toContain('svelte');
  });

  it('knows every peer dependency of the package', () => {
    expect(PEER_TOOLS).toEqual(
      Object.keys(fieldsOf(fieldOf(manifest, 'peerDependencies'))).toSorted(),
    );
  });

  it('links a tool that exits with an error to the TypeScript tool entry', () => {
    expect(hinted(new Error('prettier exited with 2: boom'))).toBe(
      `prettier exited with 2: boom. See ${textOf(troubleshootingUrl('a-typescript-or-javascript-tool-fails'))}`,
    );
  });

  it.each([
    "Cannot find package 'vitest' imported from /p/vitest.config.ts",
    "Cannot find package '@vitest/coverage-v8' imported from /p/node_modules/vitest/dist/x.js",
    "Cannot find module 'typescript/lib/tsserverlibrary.js' imported from /p/a.mjs",
  ])('links a peer that node_modules lacks to the missing-peer entry: %s', (message) => {
    expect(hinted(new Error(message))).toBe(
      `${message}. See ${textOf(troubleshootingUrl('a-peer-tool-is-missing'))}`,
    );
  });

  it('treats a package that is not a peer as a failure of the tool', () => {
    const message = "Cannot find package 'left-pad' imported from /p/src/a.ts";

    expect(hinted(new Error(message))).toBe(
      `${message}. See ${textOf(troubleshootingUrl('a-typescript-or-javascript-tool-fails'))}`,
    );
  });

  it('keeps a message that explains itself or already has a link', () => {
    const linked = withTroubleshooting('Base install failed', 'unsupported-yarn-setup');

    expect(hinted(explainedError('Run `npm install` first.'))).toBe('Run `npm install` first.');
    expect(hinted(new Error(linked))).toBe(linked);
  });

  it('keeps the failure as the cause', () => {
    const failure = new Error('boom');

    expect(withTypeScriptHint(failure).cause).toBe(failure);
  });
});

describe('a failure that is not an error', () => {
  it('keeps its text', () => {
    expect(hinted('boom')).toBe(
      `boom. See ${textOf(troubleshootingUrl('a-typescript-or-javascript-tool-fails'))}`,
    );
  });
});
