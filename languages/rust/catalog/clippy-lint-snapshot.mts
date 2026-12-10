import { spawnSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { CLIPPY_LINTS_FILE } from './clippy-lints.mts';

type Lint = { readonly name: string; readonly group: string };

const LINT_LINE = /^\s*clippy::([a-z0-9-]+)\s+(?:allow|warn|deny)\s/u;
const GROUP_LINE = /^\s*clippy::([a-z]+)\s+(clippy::.+)$/u;
const VERSION = /^clippy (\S+)/u;
const COMBINED_GROUP = 'all';
const RUN_TIMEOUT_MS = 120_000;

function snakeCase(name: string): string {
  return name.replaceAll('-', '_');
}

function groupsOf(lines: readonly string[]): Map<string, string> {
  const groups = new Map<string, string>();
  for (const line of lines) {
    const [, group = '', members = ''] = GROUP_LINE.exec(line) ?? [];
    if (group === '' || group === COMBINED_GROUP) {
      continue;
    }
    for (const member of members.split(',')) {
      groups.set(snakeCase(member.trim().replace(/^clippy::/u, '')), group);
    }
  }
  return groups;
}

export function parseClippyHelp(help: string): Lint[] {
  const lines = help.split(/\r?\n/u);
  const groups = groupsOf(lines);
  return lines
    .flatMap((line) => {
      const [, name = ''] = LINT_LINE.exec(line) ?? [];
      return name === '' ? [] : [snakeCase(name)];
    })
    .map((name) => ({ name, group: groups.get(name) ?? 'unknown' }))
    .toSorted((left, right) => left.name.localeCompare(right.name));
}

function output(program: string, args: readonly string[]): string {
  const result = spawnSync(program, args, { encoding: 'utf8', timeout: RUN_TIMEOUT_MS });
  if (result.status !== 0) {
    throw new Error(`${program} ${args.join(' ')} failed: ${result.stderr}`);
  }
  return result.stdout;
}

function main(): void {
  const version = VERSION.exec(output('cargo', ['clippy', '--version']))?.[1] ?? 'unknown';
  const lints = parseClippyHelp(output('clippy-driver', ['rustc', '-W', 'help']));
  writeFileSync(CLIPPY_LINTS_FILE, `${JSON.stringify({ version, lints }, undefined, 2)}\n`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main();
}
