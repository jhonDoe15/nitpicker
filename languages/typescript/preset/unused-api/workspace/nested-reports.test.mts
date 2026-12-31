import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { writeFiles } from '../../../../../core/diff/git/test-support/fixture-files.mts';
import { resolveLayoutFor } from '../../layout.mts';
import { codeFilesUnder } from '../walked-files.mts';
import { loadPackages } from './packages.mts';

const listed = vi.hoisted((): string[] => []);

vi.mock('node:fs', async (importOriginal) => {
  const actual = await importOriginal<typeof import('node:fs')>();
  return {
    ...actual,
    readdirSync(...args: Parameters<typeof actual.readdirSync>) {
      listed.push(String(args[0]));
      return actual.readdirSync(...args);
    },
  };
});

const layout = resolveLayoutFor({});
let root: string;

function relatives(files: readonly string[]): string[] {
  return files.map((file) => path.relative(root, file)).toSorted();
}

beforeEach(() => {
  root = mkdtempSync(path.join(tmpdir(), 'nitpicker-nested-reports-'));
  writeFiles(root, {
    'package.json': '{"name":"root","private":true,"workspaces":["packages/**"]}',
    'packages/app/package.json': '{"name":"app"}',
    'packages/lib/package.json': '{"name":"lib"}',
    'packages/lib/src/index.ts': '',
    'packages/lib/src/reports/quality/score.ts': '',
    'packages/lib/reports/quality/copies/package.json': '{"name":"copy"}',
    'packages/lib/reports/quality/copies/copy.ts': '',
    'packages/reports/quality/package.json': '{"name":"quality"}',
    'packages/app/reports/quality/package.json': '{"name":"member"}',
  });
  listed.length = 0;
});

afterEach(() => {
  rmSync(root, { recursive: true, force: true });
});

it('finds the members of a workspace without listing the report folder of one', () => {
  const { packages } = loadPackages(path.join(root, 'packages/app'), layout);

  expect(packages.map(({ name }) => name).toSorted()).toEqual([
    'app',
    'lib',
    'member',
    'quality',
    'root',
  ]);
  expect(listed).toContain(path.join(root, 'packages/lib/reports'));
  expect(listed).not.toContain(path.join(root, 'packages/lib/reports/quality'));
});

it('takes the code files of a sibling package without listing its report folder', () => {
  const sibling = path.join(root, 'packages/lib');

  const files = codeFilesUnder([sibling], layout, path.join(root, 'packages/app'));

  expect(relatives(files)).toEqual([
    'packages/lib/src/index.ts',
    'packages/lib/src/reports/quality/score.ts',
  ]);
  expect(listed).toContain(path.join(sibling, 'reports'));
  expect(listed).not.toContain(path.join(sibling, 'reports/quality'));
});
