import path from 'node:path';
import { pathInside } from '../../filesystem.mts';
import { readJson } from '../../values/json/json-read.mts';
import { appendAll } from '../../lists/lists.mts';
import { fieldOf, isPlainObject } from '../../values/readers.mts';

type Scripts = Readonly<Record<string, unknown>>;
type SchemaPush = { readonly file: string; readonly script: string; readonly command: string };

const START_SCRIPT = /^(?:pre)?(?:start|serve)(?::(?!.*(?:dev|local|watch|debug|test))[\w:.-]+)?$/u;
const SEGMENT_BREAK = /&&|\|\||[;|\n]/u;
const RUNNERS = new Set(['npm', 'pnpm', 'yarn', 'bun', 'run-s', 'run-p', 'npm-run-all']);
const PRINTERS = new Set(['echo', 'printf']);
const MAX_SCRIPTS = 20;
const SCHEMA_PUSHES = [
  /(?<![\w-])prisma\b.+?\bdb\s+push\b/u,
  /(?<![\w-])prisma\b.+?\bmigrate\s+(?:dev|reset)\b/u,
  /(?<![\w-])drizzle-kit\b.+?\bpush\b/u,
  /(?<![\w-])typeorm(?:-ts-node-(?:commonjs|esm))?\b.+?\bschema:(?:sync|drop)\b/u,
  /(?<![\w-])mikro-orm\b.+?\bschema:(?:update|create|fresh|drop)\b/u,
];

function scriptsOf(projectRoot: string, file: string): Scripts {
  const full = pathInside(projectRoot, file);
  const scripts = full === undefined ? undefined : fieldOf(readJson(full).value, 'scripts');
  return isPlainObject(scripts) ? scripts : {};
}

function segmentsOf(command: string): string[] {
  return command
    .split(SEGMENT_BREAK)
    .map((segment) => segment.trim())
    .filter((segment) => segment.length > 0 && !PRINTERS.has(segment.split(/\s+/u, 1).join('')));
}

function calledScripts(scripts: Scripts, segment: string): string[] {
  const words = segment.split(/\s+/u);
  const runner = words.findIndex((word) => RUNNERS.has(word));
  const called =
    runner === -1 ? [] : words.slice(runner + 1).filter((word) => Object.hasOwn(scripts, word));
  return called.flatMap((name) => [`pre${name}`, name]);
}

function reachedSegments(scripts: Scripts, start: string): string[] {
  const visited = new Set([start]);
  const pending = [start];
  const segments: string[] = [];
  for (const name of pending) {
    const command = scripts[name];
    const own = typeof command === 'string' ? segmentsOf(command) : [];
    appendAll(segments, own);
    const next = own
      .flatMap((segment) => calledScripts(scripts, segment))
      .filter((called) => !visited.has(called) && visited.size < MAX_SCRIPTS);
    for (const called of next) {
      visited.add(called);
    }
    appendAll(pending, next);
  }
  return segments;
}

function pushIn(segments: readonly string[]): string | undefined {
  const found = segments
    .flatMap((segment) => SCHEMA_PUSHES.map((pattern) => pattern.exec(segment)))
    .find((match) => match !== null);
  return found?.[0].replaceAll(/\s+/gu, ' ');
}

export function startSchemaPushes(projectRoot: string, files: readonly string[]): SchemaPush[] {
  return files
    .filter((file) => path.posix.basename(file) === 'package.json')
    .filter((file) => !file.split('/').includes('node_modules'))
    .flatMap((file) => {
      const scripts = scriptsOf(projectRoot, file);
      return Object.keys(scripts)
        .filter((name) => START_SCRIPT.test(name))
        .map((name) => ({ file, script: name, command: pushIn(reachedSegments(scripts, name)) }))
        .flatMap(({ command, ...rest }) => (command === undefined ? [] : [{ ...rest, command }]));
    });
}

export function startSchemaPushMessage({ file, script, command }: SchemaPush): string {
  return `The "${script}" script in ${file} runs \`${command}\`, which changes the database schema on every start without a migration: a deploy can drop columns and their data, and instances race to change the schema. Apply migrations in the deploy step instead (\`prisma migrate deploy\`, \`drizzle-kit migrate\`, \`typeorm migration:run\`, \`mikro-orm migration:up\`) and keep schema pushes for local development scripts.`;
}
