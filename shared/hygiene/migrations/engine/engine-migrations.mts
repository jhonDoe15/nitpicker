import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { findEngine } from '../../../engine/engine-binary.mts';
import { engineEnvironment } from '../../../engine/engine-environment.config.mts';
import { runEngineSync, writtenFile } from '../../../engine/engine-run.mts';
import { TOOL_RUN_CEILING_MS } from '../../../processes/deadlines.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../values/readers.mts';
import { HYGIENE_RULE_IDS } from '../../../project-rules/hygiene-rules.mts';
import { exceptionHint } from '../../rules.mts';
import { isMigrationFile } from '../migration-files.mts';
import type { RepositoryContext } from '../../check-types.mts';
import type { Finding } from '../../../values/findings.mts';

const FORWARDED = new Set<string>([
  HYGIENE_RULE_IDS.migrationChanged,
  HYGIENE_RULE_IDS.migrationNotNull,
  HYGIENE_RULE_IDS.persistedEnumChanged,
]);

type Trees = Required<
  Pick<RepositoryContext, 'projectRoot' | 'files' | 'baselineRoot' | 'baseFiles'>
>;

function engineRows(binary: string, trees: Trees): readonly unknown[] {
  const scratch = mkdtempSync(path.join(tmpdir(), 'nitpicker-migrations-'));
  try {
    function list(name: string, files: readonly string[] = []): string {
      return writtenFile(path.join(scratch, name), `${files.join('\n')}\n`);
    }
    const run = runEngineSync(
      [
        'migrations',
        '--root',
        trees.projectRoot,
        '--files',
        list('head', trees.files),
        '--base',
        String(trees.baselineRoot),
        '--base-files',
        list('base', trees.baseFiles),
      ],
      { binary, timeoutMs: TOOL_RUN_CEILING_MS },
    );
    if (run.status === 2 && run.stderr.includes('unknown command')) {
      return [];
    }
    if (run.status !== 0) {
      throw new Error(`nitpicker-engine migrations failed: ${run.stderr.trim()}`);
    }
    return listOf(fieldOf(parseJson(run.stdout), 'findings'));
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

export function engineMigrationFindings(
  tool: string,
  { projectRoot, files, baselineRoot, baseFiles }: RepositoryContext,
  binary: string | undefined = findEngine(engineEnvironment()),
): Finding[] {
  if (
    binary === undefined ||
    baselineRoot === undefined ||
    baseFiles === undefined ||
    !baseFiles.some((file) => isMigrationFile(file) || file.endsWith('.java'))
  ) {
    return [];
  }
  const rows = engineRows(binary, { projectRoot, files, baselineRoot, baseFiles }).filter((row) =>
    FORWARDED.has(textOf(fieldOf(row, 'rule'))),
  );
  return rows.map((row) => {
    const rule = textOf(fieldOf(row, 'rule'));
    const file = textOf(fieldOf(row, 'file'));
    const message = textOf(fieldOf(row, 'message'));
    return {
      tool,
      rule,
      path: file,
      identity: `${rule}|${file}|${message}`,
      message: `${message} ${exceptionHint(rule, file)}`,
      classification: 'enforceable',
      location: { line: Number(fieldOf(row, 'line')) },
    };
  });
}
