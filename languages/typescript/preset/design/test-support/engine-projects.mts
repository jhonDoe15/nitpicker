import { afterEach, vi } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { withJavascriptOracle } from '../../../../../shared/engine/notices/javascript-oracle.mts';
import { nativeCompilerPath } from '../../../adapters/typed-engine/compiler-binary.mts';
import {
  createProject,
  factsOf,
  factsViaEngine,
  type ProjectFacts,
  removeProject,
} from './project.mts';

type Files = Readonly<Record<string, string>>;

export function hasEngine(environment: Environment): boolean {
  return (
    findEngine(environment) !== undefined &&
    nativeCompilerPath() !== undefined &&
    process.platform !== 'win32'
  );
}

export const MODEL: string = [
  'export class Cart {',
  '  /** @type {string[]} */',
  '  items = [];',
  '  /** @returns {string[]} */',
  '  lines() { return this.items; }',
  '}',
  "export const KEY = 'parts';",
].join('\n');

/** Projects of one test file, with the facts each compiler gives for them; removed after each test. */
export function engineProjects(): {
  engineFacts: (files: Files) => ProjectFacts;
  bothFacts: (files: Files) => { engine: ProjectFacts; node: ProjectFacts };
} {
  const roots: string[] = [];
  afterEach(() => {
    vi.unstubAllEnvs();
    for (const root of roots.splice(0)) {
      removeProject(root);
    }
  });
  function rootOf(files: Files): string {
    vi.stubEnv('NITPICKER_TYPED_ENGINE', 'required');
    const root = createProject({ files });
    roots.push(root);
    return root;
  }
  return {
    engineFacts: (files) => factsViaEngine(rootOf(files)),
    bothFacts(files) {
      const root = rootOf(files);
      return { engine: factsViaEngine(root), node: withJavascriptOracle(() => factsOf(root)) };
    },
  };
}
