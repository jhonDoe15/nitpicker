import { mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import type { NativeDiagnostic } from '../native-api.mts';
import { projectFiles, reportedOf } from './reported-files.mts';

const base = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-reported-files-')));
const root = path.join(base, 'shop');
mkdirSync(path.join(root, 'src'), { recursive: true });
mkdirSync(path.join(base, 'cart/src'), { recursive: true });
writeFileSync(path.join(root, 'src/order.ts'), 'export const order = 1;\n');
writeFileSync(path.join(base, 'cart/src/cart.ts'), 'export const cart = 1;\n');
symlinkSync(path.join(base, 'cart'), path.join(root, 'cart-link'));

afterAll(() => {
  rmSync(base, { recursive: true, force: true });
});

function diagnostic(fileName?: string): NativeDiagnostic {
  return { fileName, pos: 0, end: 1, code: 2322, category: 1, text: 'wrong' };
}

describe.skipIf(process.platform === 'win32')('the diagnostics a type check shapes', () => {
  it('keeps those in project files and those without a file', () => {
    const own = diagnostic(path.join(root, 'src/order.ts'));
    const config = diagnostic();

    expect(reportedOf([own, config], projectFiles(root))).toEqual([own, config]);
  });

  it.each([
    ['a sibling package', path.join(base, 'cart/src/cart.ts')],
    ['a link into a sibling package', path.join(root, 'cart-link/src/cart.ts')],
  ])('leaves out those in %s', (_name, fileName) => {
    expect(reportedOf([diagnostic(fileName)], projectFiles(root))).toEqual([]);
  });

  it('keeps a JSON file outside the project, which is reported against the config', () => {
    const json = diagnostic(path.join(base, 'cart/data.json'));

    expect(reportedOf([json], projectFiles(root))).toEqual([json]);
  });

  it('keeps a file that cannot be read, so that reading it names the file', () => {
    const missing = diagnostic(path.join(base, 'gone/gone.ts'));

    expect(reportedOf([missing], projectFiles(root))).toEqual([missing]);
  });

  it('asks once per file and keeps everything without a question', () => {
    const asked: string[] = [];
    const file = path.join(root, 'src/order.ts');
    const reportsFile = (fileName: string) => {
      asked.push(fileName);
      return true;
    };

    expect(reportedOf([diagnostic(file), diagnostic(file)], reportsFile)).toHaveLength(2);
    expect(asked).toEqual([file]);
    expect(reportedOf([diagnostic(file)], undefined)).toHaveLength(1);
  });
});
