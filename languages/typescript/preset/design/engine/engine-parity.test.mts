import { withJavascriptOracle } from '../../../../../shared/engine/notices/javascript-oracle.mts';
import { chmodSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, expect, it, vi } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { nativeCompilerPath } from '../../../adapters/typed-engine/compiler-binary.mts';
import { createProject, factsOf, factsViaEngine, removeProject } from '../test-support/project.mts';

const SWITCH = 'NITPICKER_TYPED_ENGINE';
const engine = findEngine(process.env);
const hasEngine =
  engine !== undefined && nativeCompilerPath() !== undefined && process.platform !== 'win32';
const roots: string[] = [];

afterEach(() => {
  for (const root of roots.splice(0)) {
    removeProject(root);
  }
});

const FILES = {
  'src/shapes.ts': [
    'export interface Point { x: number; y: number }',
    'export class Box {',
    '  constructor(public size: number) {}',
    '  get area(): number { return this.size * this.size; }',
    '  set area(value: number) { this.size = Math.sqrt(value); }',
    '  grow(by: number): void;',
    '  grow(by: string): void;',
    '  grow(by: number | string): void { this.size += Number(by); }',
    '}',
    'export class Quoted {',
    "  get 'side'(): number { return 1; }",
    '  set side(value: number) { void value; }',
    '}',
    'export function sideOf(quoted: Quoted): number { return quoted.side; }',
  ].join('\n'),
  'src/overloads.ts': [
    "import { Box } from './shapes';",
    'export function measured(box: Box): number { return box.area; }',
    'export function pick(value: string): string;',
    'export function pick(value: number): number;',
    'export function pick(value: string | number): string | number { return value; }',
  ].join('\n'),
  'src/renamed.ts': [
    "import { type Point as Spot, Box } from './shapes';",
    "import * as shapes from './shapes';",
    "import { LIMITS as BOUNDS } from './constants';",
    'export function spotX(spot: Spot): number { return spot.x; }',
    'export function boxed(box: shapes.Box): number { return box.size; }',
    'export function firstX(points: Spot[]): number { const first = points[0]; return first ? first.x + first.y : 0; }',
    'export function viaLocal(box: Box): number { const other = box; return other.area + BOUNDS.max; }',
    'export function bounded(value: number): boolean { return value < BOUNDS.max; }',
    'export function resize(box: Box): void { box.area = 4; box.grow(1); }',
    "export function chosen(): string { return pick('a'); }",
  ].join('\n'),
  'src/constants.ts': [
    'export const LIMITS = { max: 3 };',
    'export function limited(value: number): boolean { return value < LIMITS.max; }',
  ].join('\n'),
  'src/global-script.ts': [
    'const SCRIPT_LIMIT = 3;',
    'function scriptHelper(value: number): number { return value + SCRIPT_LIMIT; }',
  ].join('\n'),
  'src/uses-global.ts':
    'export function useLimit(): number { return SCRIPT_LIMIT + scriptHelper(1); }\n',
  'src/passes.ts': [
    'export class Index { size = 3; knows(name: string) { return name.length < this.size; } }',
    'export class Money { isZero() { return true; } equals(other: Money) { return other === this; } }',
    'export interface Clock { isPast(time: number): boolean }',
    'export class Ctx {',
    '  readonly index = new Index();',
    '  next = new Index();',
    '  readonly spare?: Index;',
    '  readonly price = new Money();',
    '  constructor(readonly own: Index, readonly clock: Clock) {}',
    '  usable() { return this.index.knows("a"); }',
    '}',
    'export function asks(ctx: Ctx) { if (ctx.index.knows("a") && (ctx.own).knows("b") && ctx.clock.isPast(1) && ctx.spare!.knows("c")) return 1; }',
    'export function decides(ctx: Ctx) { if (ctx.next.knows("a") || ctx.price.isZero() || ctx.spare?.knows("b")) return 1; }',
    'export function compares(ctx: Ctx) { if (ctx.index === ctx.own || ctx["index"].knows("a")) return 1; }',
  ].join('\n'),
  'src/steps.ts': [
    'export class Job { open(): void {} async send(): Promise<void> {} close(): void {} }',
    'export async function run(job: Job, mode: number): Promise<void> {',
    '  job.open();',
    '  try {',
    '    await job.send();',
    '    try { job.send(); } finally { job.open(); job.close(); }',
    '    job.open();',
    '  } catch { job.close(); } finally { job.close(); }',
    '  switch (mode) { case 1: job.open(); job.close(); break; default: job.close(); }',
    '  void job.open();; (await job.send()); job.close()!;',
    '  if (mode > 2) job.close();',
    '  return job.send();',
    '}',
  ].join('\n'),
  'src/wired.ts': [
    'declare const register: ClassDecorator;',
    'declare const lookup: () => unknown;',
    '@register export class Decorated {}',
    'export class Cast { held = lookup() as string; }',
    'export class Bang { held = (lookup())!; }',
    'export class Shared { static readonly limit = 1; }',
    '/** @deprecated */ export class Retired {}',
    'export class Plain { constructor(private readonly inner: Cast) {} }',
    'export class Overloaded { at(x: string): void; at(x: unknown): void { void x; } }',
    'export function narrowed(value: Map<string, number>): Promise<Array<{ id: string }>> {',
    '  return Promise.resolve([{ id: String(value.size) }]);',
    '}',
  ].join('\n'),
};

function statusLoggingEngine(): string {
  const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-status-'));
  roots.push(folder);
  const log = path.join(folder, 'status.log');
  const binary = path.join(folder, 'engine');
  writeFileSync(log, '');
  writeFileSync(
    binary,
    `#!/bin/sh\n'${engine ?? ''}' "$@"\nstatus=$?\necho "$1 $status" >> '${log}'\nexit $status\n`,
  );
  chmodSync(binary, 0o755);
  vi.stubEnv('NITPICKER_ENGINE', binary);
  return log;
}

function factsWith(root: string, setting: string): unknown {
  vi.stubEnv(SWITCH, setting);
  try {
    return factsViaEngine(root);
  } finally {
    vi.unstubAllEnvs();
  }
}

it.runIf(hasEngine)(
  'gives the Node facts for overloads, accessor pairs, renamed imports and script globals',
  () => {
    const root = createProject({ files: FILES });
    roots.push(root);

    const log = statusLoggingEngine();
    const viaEngine = factsWith(root, 'required');

    expect(readFileSync(log, 'utf8')).toBe('typescript-typed 0\n');
    expect(viaEngine).toEqual(withJavascriptOracle(() => factsOf(root)));
  },
);
