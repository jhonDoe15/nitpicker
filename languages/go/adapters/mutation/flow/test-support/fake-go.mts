import { writeFileSync } from 'node:fs';
import path from 'node:path';
import type { Spawn } from '../../../go-types.mts';

export const PACKAGE = 'example.com/shop/shop';

export const FEE = [
  'package shop',
  '',
  'func Fee(total int) int {',
  '\tif total > 100 {',
  '\t\treturn 5',
  '\t}',
  '\treturn 0',
  '}',
  '',
].join('\n');

type Outcome = { status: number; text: string; error?: NodeJS.ErrnoException };

type Fake = {
  mutants: (root: string) => readonly object[];
  testers?: string | ((cwd: string) => string);
  events: (args: readonly string[], cwd: string) => Outcome;
};

export function event(action: string, fields: object = {}): string {
  return JSON.stringify({ Action: action, Package: PACKAGE, ...fields });
}

function listing(testers: Fake['testers'], args: readonly string[], cwd: string) {
  if (args.includes('-test')) {
    return typeof testers === 'function'
      ? testers(cwd)
      : (testers ?? `${PACKAGE}.test\t${PACKAGE}`);
  }
  return `${PACKAGE}\t${path.join(cwd, 'shop')}\tfee.go\t\t1\t0\n`;
}

function testRun(events: Fake['events'], args: readonly string[], cwd: string) {
  const { status, text, error } = events(args, cwd);
  const profile = args.find((arg) => arg.startsWith('-coverprofile='));
  if (profile !== undefined) {
    writeFileSync(profile.slice(profile.indexOf('=') + 1), 'mode: atomic\n');
  }
  return { status, stdout: text, ...(error === undefined ? {} : { error }) };
}

export function fakeGo({ mutants, events, testers }: Fake): Spawn {
  return (program, args, options) => {
    const [command = ''] = args;
    const cwd = String(options.cwd);
    if (command === 'build') {
      writeFileSync(String(args[2]), '');
    }
    if (command === 'mutants') {
      writeFileSync(String(args[3]), JSON.stringify(mutants(String(args[1]))));
    }
    if (command === 'test') {
      return testRun(events, args, cwd);
    }
    return { status: 0, stdout: command === 'list' ? listing(testers, args, cwd) : program };
  };
}
