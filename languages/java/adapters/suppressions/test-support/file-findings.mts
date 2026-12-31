import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { suppressionFindings } from '../java-suppressions.mts';
import type { InlineFinding } from '../suppression-types.mts';

export function fileFindings(source: string, filePath: string): InlineFinding[] {
  const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-suppressions-'));
  const file = path.join(folder, 'Source.java');
  try {
    writeFileSync(file, source);
    return suppressionFindings([{ path: file, display: filePath }]);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}
