import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import {
  reachableModules,
  resolveModuleSpecifier,
} from '../../../../modules/module-resolution.mts';
import { readStamped } from '../../../../modules/stamped-file-cache.mts';
import type { ModuleAlias } from '../../../../modules/typed/module-types.mts';
import { scanDomEvidence, type DomEvidence } from './dom-evidence.mts';

export type { ModuleAlias };

type Verdict = boolean | undefined;
type StampedCache<Value> = Map<string, { readonly stamp: string; readonly value: Value }>;

const LIMITS = { maxDepth: 8, maxFiles: 200 };
const COMPONENT_MODULE = /\.(?:[jt]sx|vue|svelte|astro)$/u;
const SCANNED_MODULE = /\.[cm]?[jt]sx?$/u;

const evidenceCache: StampedCache<DomEvidence> = new Map();

function evidenceOf(file: string): DomEvidence | undefined {
  return readStamped(evidenceCache, file, (scanned) =>
    scanDomEvidence(readFileSync(scanned, 'utf8'), scanned),
  );
}

function scannedEvidence(file: string): DomEvidence | undefined {
  return SCANNED_MODULE.test(file) && !file.endsWith('.d.ts') ? evidenceOf(file) : undefined;
}

function domVerdict(file: string, componentsUseDom: boolean): Verdict {
  if (componentsUseDom && COMPONENT_MODULE.test(file)) {
    return true;
  }
  const evidence = scannedEvidence(file);
  if (evidence?.touchesDom === true) {
    return true;
  }
  return evidence?.opaque === true ? undefined : false;
}

function closureVerdict(
  entryFile: string,
  {
    entrySpecifiers,
    aliases,
    componentsUseDom,
  }: {
    readonly entrySpecifiers: readonly string[];
    readonly aliases: readonly ModuleAlias[];
    readonly componentsUseDom: boolean;
  },
): Verdict {
  function specifiersOf(file: string): readonly string[] {
    return file === entryFile ? entrySpecifiers : (scannedEvidence(file)?.specifiers ?? []);
  }
  for (const step of reachableModules(entryFile, specifiersOf, { ...LIMITS, aliases })) {
    const verdict = step.file === undefined ? undefined : domVerdict(step.file, componentsUseDom);
    if (verdict !== false) {
      return verdict;
    }
  }
  return false;
}

export function closureUsesDom(
  entryFile: string,
  entrySpecifiers: readonly string[],
  aliases: readonly ModuleAlias[] = [],
): Verdict {
  return closureVerdict(entryFile, { entrySpecifiers, aliases, componentsUseDom: true });
}

const SETUP_ENTRY = '__nitpicker_setup_entry__.ts';

function isPackageEntry(
  entry: string,
  directory: string,
  aliases: readonly ModuleAlias[],
): boolean {
  const resolved = resolveModuleSpecifier(entry, path.join(directory, SETUP_ENTRY), { aliases });
  return resolved.kind === 'package' && resolved.path === undefined;
}

function setupFileVerdict(
  entry: string,
  directory: string,
  aliases: readonly ModuleAlias[],
): Verdict {
  if (path.isAbsolute(entry) ? !existsSync(entry) : isPackageEntry(entry, directory, aliases)) {
    return undefined;
  }
  const syntheticFile = path.join(directory, SETUP_ENTRY);
  const { specifiers } = scanDomEvidence(`import ${JSON.stringify(entry)};`, syntheticFile);
  return closureVerdict(syntheticFile, {
    entrySpecifiers: specifiers,
    aliases,
    componentsUseDom: false,
  });
}

export function setupUsesDom(
  setupFiles: readonly string[],
  directory: string,
  aliases: readonly ModuleAlias[] = [],
): boolean {
  return setupFiles.some((entry) => setupFileVerdict(entry, directory, aliases) !== false);
}
