import { engineRuleFindings } from '../../test-support/engine-report.mts';
import type { FindingRow } from '../../../rust-types.mts';

const RULE = 'no-silent-error-drop';
const HEADER = 'use std::{fs, io, path::Path};\n\n';

export function droppedErrors(code: string): FindingRow[] {
  return engineRuleFindings({ 'src/lib.rs': `${HEADER}${code}` }).filter(
    ({ rule }) => rule === RULE,
  );
}

export function droppedLines(code: string): string[] {
  const lines = code.split('\n');
  return droppedErrors(code).map(({ location }) =>
    String(lines[(location?.line ?? 0) - 1 - HEADER.split('\n').length + 1]).trim(),
  );
}

export function inSave(statement: string): string {
  return `pub fn save(path: &Path, text: &str) {\n    ${statement}\n}\n`;
}
