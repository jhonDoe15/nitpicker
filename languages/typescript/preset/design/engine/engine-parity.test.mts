import { afterEach, expect, it, vi } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { nativeCompilerPath } from '../../../adapters/typed-engine/compiler-binary.mts';
import { createProject, factsOf, removeProject } from '../test-support/project.mts';

const SWITCH = 'NITPICKER_TYPED_ENGINE';
const hasEngine =
  findEngine(process.env) !== undefined &&
  nativeCompilerPath() !== undefined &&
  process.platform !== 'win32';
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
};

function factsWith(root: string, setting: string): unknown {
  vi.stubEnv(SWITCH, setting);
  try {
    return factsOf(root);
  } finally {
    vi.unstubAllEnvs();
  }
}

it.runIf(hasEngine)(
  'gives the Node facts for overloads, accessor pairs, renamed imports and script globals',
  () => {
    const root = createProject({ files: FILES });
    roots.push(root);

    const viaEngine = factsWith(root, 'required');

    expect(viaEngine).toEqual(factsWith(root, 'off'));
  },
);
