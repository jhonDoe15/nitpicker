import { existsSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { eslintRegistrySources } from './eslint-registry.mjs';
import { KOTLIN_SCAN_REGISTRY, kotlinScanRegistrySource } from './kotlin-scan-registry.mjs';
import { pmdRulesetSources } from './pmd-rulesets.mjs';
import { DATA_FLAG, generate, requireTypeStripping } from './rule-meta/run-mode.mjs';
import { RUFF_OPTION, refreshSnapshots } from './refresh/snapshots.mjs';
import { removeStaleParts, writeGenerated } from './refresh/write-generated.mjs';
import { whenInvoked } from '../../shared/entry/when-invoked.mjs';

const repositoryRoot = path.resolve(import.meta.dirname, '../..');
const STRIPS_TYPES = typeof process.features.typescript === 'string';
const RULE_META_SOURCE = path.join(repositoryRoot, 'scripts/reference/rule-meta/rule-meta.mts');

export function referenceModuleFile(root, stripsTypes) {
  const source = path.join(root, 'core/reference/generate.mts');
  const opened =
    stripsTypes && existsSync(source) ? source : path.join(root, 'core/reference/generate.mjs');
  if (!existsSync(opened)) {
    throw new Error(
      `${path.relative(root, opened)} is missing: this Node.js cannot strip types, so ` +
        'run node scripts/typescript/emit.mjs first or use Node.js 22.18 or newer',
    );
  }
  return opened;
}

function referenceModule() {
  return import(pathToFileURL(referenceModuleFile(repositoryRoot, STRIPS_TYPES)).href);
}

async function ruleMetaEntries() {
  requireTypeStripping(STRIPS_TYPES);
  const { RULE_META_FILE, ruleMetaSource } = await import(pathToFileURL(RULE_META_SOURCE).href);
  return [[RULE_META_FILE, await ruleMetaSource(repositoryRoot)]];
}

async function buildEslintInventory({ liveEslintInventory, writeEslintInventory }) {
  writeEslintInventory(`${JSON.stringify(await liveEslintInventory())}\n`);
}

const FLAGS = ['--check', DATA_FLAG, '--refresh-jvm'];
const USAGE =
  'Usage: node scripts/reference/gen-rules.mjs [--check | --data] [--refresh-jvm] [--refresh-ruff[=<path>]]\n';

function writeData({ reference }) {
  writeGenerated(repositoryRoot, reference.referenceDataFiles(repositoryRoot));
  return 0;
}

function writeAll({ reference }) {
  writeGenerated(repositoryRoot, reference.referenceFiles(repositoryRoot));
  return 0;
}

export function reportStale(registry, reference, stderr) {
  const generated = new Map([...registry, ...reference.referenceDataFiles(repositoryRoot)]);
  const stale = reference.staleReferenceFiles(repositoryRoot, generated);
  if (stale.length > 0) {
    stderr.write(`Stale (run npm run gen:rules): ${stale.join(', ')}\n`);
  }
  return stale.length === 0 ? 0 : 1;
}

/**
 * Regenerates the plugin rule map, the Kotlin scan module list, the PMD rulesets, the ESLint
 * inventory, the data files and the uncommitted pages. `--check` lists stale registries and data
 * files, `--data` writes only the data files. `--refresh-ruff[=<path>]` and `--refresh-jvm` first
 * rewrite the ruff snapshot and the texts of the pinned JVM tools.
 */
export async function main(options, { stderr }) {
  if (!options.every((option) => FLAGS.includes(option) || RUFF_OPTION.test(option))) {
    stderr.write(USAGE);
    return 2;
  }
  return generate(options, {
    registry: async () => [
      ...(await eslintRegistrySources(repositoryRoot)),
      [KOTLIN_SCAN_REGISTRY, await kotlinScanRegistrySource(repositoryRoot)],
      ...pmdRulesetSources(repositoryRoot),
    ],
    ruleMeta: ruleMetaEntries,
    writeRegistry(registry) {
      removeStaleParts(repositoryRoot, registry);
      writeGenerated(repositoryRoot, registry);
    },
    reference: referenceModule,
    async refresh(reference) {
      await buildEslintInventory(reference);
      await refreshSnapshots(options, { stderr, reference, root: repositoryRoot });
    },
    reportStale: ({ registry, reference }) => reportStale(registry, reference, stderr),
    writeData,
    writeAll,
  });
}

await whenInvoked(import.meta.url, async (args) => {
  process.exitCode = await main(args, { stderr: process.stderr });
});
