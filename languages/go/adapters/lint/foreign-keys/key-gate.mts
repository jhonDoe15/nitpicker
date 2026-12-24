import { readSource } from '../../../../../shared/hygiene/migrations/revision-graph.mts';
import {
  foreignKeyGate,
  schemaProjectFiles,
} from '../../../../../shared/hygiene/schema/foreign-key-gate.mts';
import { yamlDocuments } from '../../../../../core/tooling/yaml/yaml-documents.mts';
import { BLOCK_COMMENT } from '../../../../../shared/patterns/text-patterns.mts';

type GateEntry = { readonly tool: string; readonly rule: string; readonly file: string };

const TOOL = 'go-rules';
const RULE = 'unindexed-foreign-key';
const GORM_OFF =
  /\b(?:DisableForeignKeyConstraintWhenMigrating|IgnoreRelationshipsWhenMigrating)\s*[:=]\s*true\b/u;
const LINE_COMMENT = /\/\/[^\n]*/gu;
const ENT_OFF = /\bWithForeignKeys\s*\(\s*false\s*\)/u;

function isForeignKey(entry: GateEntry) {
  return entry.tool === TOOL && entry.rule === RULE;
}

function isSourceFile(file: string) {
  return (
    file.endsWith('.go') && !file.endsWith('_test.go') && !file.split('/').includes('testdata')
  );
}

function code(text: string) {
  return text.replaceAll(BLOCK_COMMENT, '').replaceAll(LINE_COMMENT, '');
}

function constraintsTurnedOff(projectRoot: string) {
  return schemaProjectFiles(projectRoot)
    .filter(isSourceFile)
    .some((file) => {
      const text = code(readSource(projectRoot, file) ?? '');
      return GORM_OFF.test(text) || ENT_OFF.test(text);
    });
}

export function withoutGatedForeignKeys<Entry extends GateEntry>(
  projectRoot: string,
  entries: readonly Entry[],
): readonly Entry[] {
  if (!entries.some(isForeignKey)) {
    return entries;
  }
  if (constraintsTurnedOff(projectRoot)) {
    return entries.filter((entry) => !isForeignKey(entry));
  }
  const reports = foreignKeyGate(projectRoot, yamlDocuments);
  return entries.filter((entry) => !isForeignKey(entry) || reports(entry.file));
}
