import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { fieldOf, parseJson, textsOf } from '../../../../shared/values/readers.mts';
import type { EngineEnvironment } from '../../../../shared/engine/engine-run.mts';
import type { Finding } from '../../../../shared/values/findings.mts';
import { runEnvironment } from '../spotbugs/left/left-environment.config.mts';
import { leftDetectorNotes } from '../spotbugs/left/left-detectors.mts';
import { bytecodeOnlyNotes } from './bytecode-only.mts';
import { errorPronePlanNotes } from '../../adapters/errorprone/plans/plan-notes.mts';
import {
  engineFailureFindings,
  engineNoticesUnder,
  engineRunNotes,
} from '../../../../shared/engine/notices/engine-notices.mts';

type ReportedModule = { readonly dir: string; readonly reportRoot: string };
type RunNote = { readonly tool: string; readonly message: string };
type OutsidePlace = {
  readonly roots: readonly string[];
  readonly moduleDir: string;
  readonly manifest: unknown;
};

const MANIFEST = 'manifest.json';

function outsideSourceRoots(manifest: unknown): string[] {
  return textsOf(fieldOf(manifest, 'outsideSourceRoots'));
}

function isWithin(file: string, folder: string): boolean {
  return file === folder || file.startsWith(folder + path.sep);
}

export function isInOutsideRoot(
  file: string,
  { roots, moduleDir, manifest }: OutsidePlace,
): boolean {
  const absolute = path.resolve(file);
  const outside = outsideSourceRoots(manifest);
  return roots.some((root) =>
    outside.some((folder) => isWithin(absolute, path.resolve(root, moduleDir, folder))),
  );
}

function manifestOf(reportRoot: string): unknown {
  const file = path.join(reportRoot, MANIFEST);
  return existsSync(file) ? parseJson(readFileSync(file, 'utf8')) : undefined;
}

function moduleNotes({ dir, reportRoot }: ReportedModule): string[] {
  const manifest = manifestOf(reportRoot);
  const where =
    fieldOf(manifest, 'build') === 'maven' ? 'its Maven module folder' : 'the project folder';
  return outsideSourceRoots(manifest).map((folder) => {
    const shown = path.posix.normalize(path.posix.join(dir === '' ? '.' : dir, folder));
    return (
      `The source folder ${shown} is outside ${where}, so the source tools did not check its files; ` +
      'move it inside, or run nitpicker from a folder that contains it, to check them.'
    );
  });
}

export function outsideRootNotes(modules: readonly ReportedModule[]): RunNote[] {
  return [...new Set(modules.flatMap(moduleNotes))].toSorted().map((message) => ({
    tool: 'java',
    message,
  }));
}

export function javaRunNotes(
  modules: readonly ReportedModule[],
  root: string,
  environment: EngineEnvironment = runEnvironment(),
): RunNote[] {
  return [
    ...outsideRootNotes(modules),
    ...bytecodeOnlyNotes(
      root,
      modules.map(({ dir }) => dir),
    ),
    ...errorPronePlanNotes(modules, root),
    ...leftDetectorNotes(
      modules.map(({ reportRoot }) => reportRoot),
      environment,
    ),
    ...engineRunNotes(engineNoticesUnder(modules.map(({ reportRoot }) => reportRoot))),
  ];
}

export function javaEngineFailures(modules: readonly ReportedModule[]): Finding[] {
  return engineFailureFindings(engineNoticesUnder(modules.map(({ reportRoot }) => reportRoot)));
}
