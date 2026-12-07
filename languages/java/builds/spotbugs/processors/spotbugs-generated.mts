import { existsSync, statSync } from 'node:fs';
import path from 'node:path';
import { isInsideDirectory } from '../../../../../shared/paths/contained-path.mts';
import { javaFilesIn } from '../../errorprone/processors/processor-sources.mts';

/** The generated sources the build hands the engine, and whether SpotBugs analyzes them like hand-written ones. */
export type GeneratedPlan = {
  readonly sources: readonly string[];
  readonly generatedRoots?: readonly string[];
  readonly analyzeGenerated: boolean;
};

function existingRoots(plan: GeneratedPlan): string[] {
  return (plan.generatedRoots ?? []).filter(
    (root) => existsSync(root) && statSync(root).isDirectory(),
  );
}

/** The generated folders the engine reads as context: SpotBugs only analyzes the hand-written classes next to them. */
export function contextRootsOf(plan: GeneratedPlan): string[] {
  return plan.analyzeGenerated ? [] : existingRoots(plan);
}

/** Every source the engine parses: the plan's own and each `.java` under a generated folder. */
export function listedSources(plan: GeneratedPlan): string[] {
  return [...new Set([...plan.sources, ...existingRoots(plan).flatMap(javaFilesIn)])].toSorted();
}

/** The listed sources the engine reports on, which are the ones outside its context folders. */
export function reportedSources(plan: GeneratedPlan): string[] {
  return outsideContext(listedSources(plan), contextRootsOf(plan));
}

export function outsideContext(files: readonly string[], roots: readonly string[]): string[] {
  return files.filter((file) => !roots.some((root) => isInsideDirectory(root, path.resolve(file))));
}

/** The environment that has the engine read the generated folders as context and report nothing in them. */
export function contextEnvironment(plan: GeneratedPlan): Readonly<Record<string, string>> {
  const roots = contextRootsOf(plan);
  return roots.length === 0 ? {} : { NP_SB_CONTEXT_ROOTS: roots.join(path.delimiter) };
}
