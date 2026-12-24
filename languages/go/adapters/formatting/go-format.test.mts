import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { formatFindings } from '../typed/go-run-readers.mts';
import { createGoContext } from '../go-steps.mts';
import { unformattedFiles } from './go-format.mts';

const roots: string[] = [];

afterEach(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

function contextWith({
  config,
  precedence,
  from,
}: {
  config: string;
  precedence: readonly string[];
  from?: string;
}) {
  const policyRoot = mkdtempSync(path.join(tmpdir(), 'nitpicker-go-format-message-'));
  roots.push(policyRoot);
  writeFileSync(path.join(policyRoot, '.golangci.yml'), config);
  return { policyRoot, toolPrecedence: { gofumpt: precedence }, formatting: { from } };
}

const GOFUMPT_EXTRA =
  'version: "2"\nformatters:\n  settings:\n    gofumpt:\n      extra-rules: true\n';

describe('formatFindings', () => {
  it('names the exact command with the options the check used', () => {
    const context = contextWith({
      config: GOFUMPT_EXTRA,
      precedence: ['project'],
      from: '.golangci.yml',
    });

    expect(formatFindings(context, { formatter: 'gofumpt', files: ['shop/cart.go'] })).toEqual([
      {
        tool: 'gofumpt',
        rule: 'format',
        path: 'shop/cart.go',
        identity: 'format',
        message:
          "File is not formatted with gofumpt (the project's formatter, from .golangci.yml). " +
          'Run `nitpicker --fix`, or format the file with `gofumpt -extra -w <file>`.',
        classification: 'enforceable',
      },
    ]);
  });

  it('leaves out the project options when the project config does not win', () => {
    const context = contextWith({ config: GOFUMPT_EXTRA, precedence: ['nitpicker'] });

    expect(formatFindings(context, { formatter: 'gofumpt', files: ['a.go'] })[0]?.message).toBe(
      'File is not formatted with gofumpt. Run `nitpicker --fix`, or format the file with `gofumpt -w <file>`.',
    );
  });
});

describe('a Go toolchain that prints nothing', () => {
  it('finds no unformatted file, with gofmt taken from an empty GOROOT', () => {
    const calls: string[] = [];
    const context = createGoContext({
      projectRoot: '/nowhere',
      reportRoot: '/nowhere',
      environment: {},
      spawn: (program: string, args: readonly string[]) => {
        calls.push([program, ...args].join(' '));
        return { status: 0 };
      },
    });

    expect(unformattedFiles(context, 'gofmt', ['cart.go'])).toEqual([]);
    expect(calls).toEqual(['go env GOROOT', 'bin/gofmt -l cart.go']);
  });
});
