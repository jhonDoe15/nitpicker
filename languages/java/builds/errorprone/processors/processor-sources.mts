import { existsSync, readdirSync, statSync } from 'node:fs';
import path from 'node:path';
import { ownClasses, runsLombok, runsProcessors, valuesAfter } from '../engine-arguments.mts';
import { ruleMessages } from '../engine-diagnostics.mts';

const PROCESSOR_OUTPUT = '--processor-output=';
const REWRITTEN = '_Rewritten';

/** The folders where the build's own compile let annotation processors write sources. */
export function processorOutputs(head: readonly string[]): string[] {
  return valuesAfter(head, PROCESSOR_OUTPUT).filter(
    (root) => existsSync(root) && statSync(root).isDirectory(),
  );
}

function javaFilesIn(root: string): string[] {
  return readdirSync(root, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name.endsWith('.java'))
    .map((entry) => path.join(entry.parentPath, entry.name))
    .toSorted();
}

/** The processor folders that hold none of the listed sources: there the engine types code and reports nothing. */
export function contextRoots(head: readonly string[], sources: readonly string[]): string[] {
  const listed = sources.map((source) => path.resolve(source));
  return processorOutputs(head).filter((root) => {
    const inside = `${path.resolve(root)}${path.sep}`;
    return !listed.some((source) => source.startsWith(inside));
  });
}

/** The sources processors wrote that the source set does not list: the engine types them and reports nothing there. */
export function contextFiles(head: readonly string[], sources: readonly string[]): string[] {
  return contextRoots(head, sources).flatMap(javaFilesIn);
}

/**
 * The environment that has the engine skip the processors' sources and, unless Lombok runs, compare each class with its
 * class file. Lombok sets get no comparison: it would flag every member Lombok writes, which `--lombok --classes` models.
 */
export function auditEnvironment(
  head: readonly string[],
  sources: readonly string[],
): Readonly<Record<string, string>> {
  if (!runsProcessors(head)) {
    return {};
  }
  if (runsLombok(head)) {
    return { NP_EP_CONTEXT_ROOTS: contextRoots(head, sources).join(path.delimiter) };
  }
  return {
    NP_EP_AUDIT_CLASSES: ownClasses(head).join(path.delimiter),
    NP_EP_CONTEXT_ROOTS: contextRoots(head, sources).join(path.delimiter),
  };
}

/** The classes the engine found changed by a processor, each with what differs from its source. */
export function rewrittenOf(report: unknown): string[] {
  return ruleMessages(report, REWRITTEN);
}
