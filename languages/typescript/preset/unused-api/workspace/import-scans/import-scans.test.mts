import {
  chmodSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { importScans } from './import-scans.mts';
import { scannedText, textOf } from './scanned-text.mts';
import {
  IMPORT_SCANS_VARIABLE,
  emptyScanCache,
  knownScans,
  recordScans,
  stampOf,
} from './shared-scans.mts';
import { fieldOf, parseJson } from '../../../../../../shared/values/readers.mts';

const ENGINE_OFF = { NITPICKER_STRUCTURE_ENGINE: 'off' };
const FAKE_ENGINE = `#!/usr/bin/env node
const { readFileSync, statSync, writeFileSync } = require('node:fs');
const args = process.argv.slice(2);
const list = args[args.indexOf('--files') + 1];
const out = args[args.indexOf('--out') + 1];
const lines = readFileSync(list, 'utf8').split('\\n').filter(Boolean).map((line) => {
  const file = line.split('\\t')[0];
  const stat = statSync(file, { bigint: true });
  return JSON.stringify({ file, size: Number(stat.size), mtime: String(stat.mtimeNs),
    imports: ['from-engine'], reexports: true });
});
writeFileSync(out, lines.map((line) => line + '\\n').join(''));
`;

const MIXED_ENGINE = `#!/usr/bin/env node
const { readFileSync, statSync, unlinkSync, writeFileSync } = require('node:fs');
const args = process.argv.slice(2);
const list = args[args.indexOf('--files') + 1];
const out = args[args.indexOf('--out') + 1];
const lines = [JSON.stringify({ unrelated: true })];
for (const line of readFileSync(list, 'utf8').split('\\n').filter(Boolean)) {
  const file = line.split('\\t')[0];
  const name = file.slice(file.lastIndexOf('/') + 1);
  if (name.startsWith('gone')) {
    lines.push(JSON.stringify({ file, missing: true }));
  } else if (name.startsWith('odd')) {
    lines.push(JSON.stringify({ file }));
  } else if (name.startsWith('vanish')) {
    unlinkSync(file);
  } else {
    const stat = statSync(file, { bigint: true });
    lines.push(JSON.stringify({ file, size: Number(stat.size), mtime: String(stat.mtimeNs),
      imports: ['from-engine'], reexports: false }));
  }
}
writeFileSync(out, lines.map((line) => line + '\\n').join(''));
`;

let root: string;

function written(name: string, text: string): string {
  const file = path.join(root, name);
  mkdirSync(path.dirname(file), { recursive: true });
  writeFileSync(file, text);
  return file;
}

function plant(folder: string, file: string, imports: readonly string[], mtime?: string): void {
  const stat = statSync(file, { bigint: true });
  const entry = { file, size: Number(stat.size), mtime: mtime ?? String(stat.mtimeNs), imports };
  mkdirSync(folder, { recursive: true });
  writeFileSync(
    path.join(folder, `planted-${path.basename(file)}.jsonl`),
    `${JSON.stringify(entry)}\n`,
  );
}

beforeEach(() => {
  root = mkdtempSync(path.join(tmpdir(), 'nitpicker-import-scans-'));
});

afterEach(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('import scans', () => {
  it('scans each file that exists as the compiler pre-scan reads it', () => {
    const text = `import a from 'a';\nexport * from './b';\nconst c = import(\`./c/\${name}\`);\n`;
    const file = written('one.ts', text);
    const scans = importScans([file, path.join(root, 'missing.ts')], ENGINE_OFF);
    expect([...scans.keys()]).toEqual([file]);
    expect(scans.get(file)).toEqual({ file, ...stampOf(file), ...scannedText(text) });
    expect(scans.get(file)?.imports).toEqual(['a', './b', './c/']);
    expect(scans.get(file)?.reexports).toBe(true);
  });

  it('reuses a scan another project of the run recorded while the file is unchanged', () => {
    const folder = path.join(root, 'shared');
    const file = written('reused.ts', "import 'real';\n");
    plant(folder, file, ['recorded']);
    const scans = importScans([file], { ...ENGINE_OFF, [IMPORT_SCANS_VARIABLE]: folder });
    expect(scans.get(file)?.imports).toEqual(['recorded']);
  });

  it('scans a file again when it changed since the recorded scan', () => {
    const folder = path.join(root, 'shared');
    const file = written('changed.ts', "import 'real';\n");
    plant(folder, file, ['recorded'], '1');
    const scans = importScans([file], { ...ENGINE_OFF, [IMPORT_SCANS_VARIABLE]: folder });
    expect(scans.get(file)?.imports).toEqual(['real']);
  });

  it('records its own scans for the other projects of the run', () => {
    const folder = path.join(root, 'shared');
    const file = written('recorded.ts', "import 'first';\n");
    importScans([file], { ...ENGINE_OFF, [IMPORT_SCANS_VARIABLE]: folder });
    const parts = readdirSync(folder).filter((name) => name.endsWith('.jsonl'));
    const recorded = parts.flatMap((name) =>
      readFileSync(path.join(folder, name), 'utf8').split('\n'),
    );
    expect(recorded.filter(Boolean).map((line) => fieldOf(parseJson(line), 'imports'))).toEqual([
      ['first'],
    ]);
    const engine = written('engine.cjs', FAKE_ENGINE);
    chmodSync(engine, 0o755);
    const again = importScans([file], {
      NITPICKER_ENGINE: engine,
      [IMPORT_SCANS_VARIABLE]: folder,
    });
    expect(again.get(file)?.imports).toEqual(['first']);
  });

  it('takes new scans from the engine when there is one', () => {
    const engine = written('engine.cjs', FAKE_ENGINE);
    chmodSync(engine, 0o755);
    const file = written('engine-scanned.ts', "import 'node';\n");
    const scans = importScans([file], { NITPICKER_ENGINE: engine });
    expect(scans.get(file)).toEqual({
      file,
      ...stampOf(file),
      imports: ['from-engine'],
      reexports: true,
    });
  });

  it('keeps the engine answers apart from files it reports missing, vanished or cannot describe', () => {
    const engine = written('mixed-engine.cjs', MIXED_ENGINE);
    chmodSync(engine, 0o755);
    const answered = written('answered.ts', "import 'node';\n");
    const gone = written('gone.ts', "import 'node';\n");
    const odd = written('odd.ts', "import 'odd-import';\n");
    const vanish = written('vanish.ts', "import 'node';\n");
    const scans = importScans([answered, gone, odd, vanish], { NITPICKER_ENGINE: engine });
    expect([...scans.keys()]).toEqual([answered, odd]);
    expect(scans.get(answered)?.imports).toEqual(['from-engine']);
    expect(scans.get(odd)?.imports).toEqual(['odd-import']);
  });

  it('skips recorded lines that are blank or do not describe a scan', () => {
    const folder = path.join(root, 'shared');
    const file = written('described.ts', "import 'real';\n");
    mkdirSync(folder, { recursive: true });
    writeFileSync(path.join(folder, 'odd.jsonl'), `\n${JSON.stringify({ file })}\n`);
    const scans = importScans([file], { ...ENGINE_OFF, [IMPORT_SCANS_VARIABLE]: folder });
    expect(scans.get(file)?.imports).toEqual(['real']);
  });

  it('reads a file as text and reports a missing one as nothing', () => {
    const file = written('plain.ts', 'text');
    expect(textOf(file)).toBe('text');
    expect(textOf(path.join(root, 'absent.ts'))).toBeUndefined();
    expect(() => textOf(root)).toThrow('EISDIR: illegal operation on a directory, read');
  });

  it('ignores a recorded part it cannot read', () => {
    const folder = path.join(root, 'shared');
    mkdirSync(path.join(folder, 'unreadable.jsonl'), { recursive: true });
    const cache = emptyScanCache();

    expect(knownScans(cache, folder).size).toBe(0);
    expect(cache.readParts.size).toBe(0);
  });

  it('records nothing for a folder that cannot hold its parts', () => {
    const file = written('kept.ts', "import 'kept';\n");
    const stamp = stampOf(file);
    const entry = { file, size: '1', mtime: stamp?.mtime, imports: ['kept'], reexports: false };
    const cache = emptyScanCache();

    expect(recordScans(cache, path.parse(root).root, [entry])).toEqual({ kind: 'outside-folder' });
    expect([...cache.known.keys()]).toEqual([file]);
  });
});
