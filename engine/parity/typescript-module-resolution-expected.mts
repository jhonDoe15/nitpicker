// Writes what nitpicker's TypeScript module resolution answers for a list of projects, for comparison with the
// `file` and `path` fields of `nitpicker-engine typescript-imports`.
// Usage: node engine/parity/typescript-module-resolution-expected.mts <projects.json> <out.json>
// Each project is `{name, files: {path: text}, probes: {path: [specifier]}}`; a path ending in `/` is a folder. Every
// probe file imports its specifiers, one per line. The answers name files relative to the project, `<outside>` for a
// file outside it.
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, relative } from 'node:path';
import { resolveModuleSpecifier } from '../../languages/typescript/preset/modules/module-resolution.mts';

interface Project {
  name: string;
  files: Record<string, string>;
  probes: Record<string, string[]>;
}

const [list, out] = process.argv.slice(2);
if (list === undefined || out === undefined) {
  throw new Error('usage: typescript-module-resolution-expected.mts <projects.json> <out.json>');
}

function written(path: string, text: string): boolean {
  try {
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, text);
    return true;
  } catch {
    return false;
  }
}

function materialized(root: string, project: Project): string[] {
  for (const [file, text] of Object.entries(project.files)) {
    if (file.endsWith('/')) {
      mkdirSync(join(root, file), { recursive: true });
    } else {
      written(join(root, file), text);
    }
  }
  const probes = Object.entries(project.probes);
  return probes.filter(([file, specifiers]) => written(join(root, file), specifiers.map(imported).join(''))).map(first);
}

function imported(specifier: string): string {
  return `import ${JSON.stringify(specifier)};\n`;
}

function first(entry: [string, string[]]): string {
  return entry[0];
}

function shown(root: string, path: string | undefined): string | null {
  if (path === undefined) {
    return null;
  }
  const inside = relative(root, path);
  return inside.startsWith('..') ? '<outside>' : inside;
}

const projects: Project[] = JSON.parse(readFileSync(list, 'utf8'));
const work = mkdtempSync(join(tmpdir(), 'nitpicker-module-resolution-'));
const rows = projects.flatMap((project) => {
  const root = join(work, project.name);
  return materialized(root, project).flatMap((probe) =>
    (project.probes[probe] ?? []).map((source) => {
      const found = resolveModuleSpecifier(source, join(root, probe));
      const file = found.kind === 'file' ? found.path : undefined;
      return { project: project.name, probe, source, file: shown(root, file), path: shown(root, found.path) };
    }),
  );
});
rmSync(work, { recursive: true, force: true });
writeFileSync(out, `[\n${rows.map((row) => JSON.stringify(row)).join(',\n')}\n]\n`);
