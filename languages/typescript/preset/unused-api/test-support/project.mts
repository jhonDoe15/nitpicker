import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import type { Finding } from '../../../../../shared/values/findings.mts';
import { typedFindings } from '../../structure/test-support/typed-findings.mts';

type Files = Readonly<Record<string, unknown>>;
type Policy = Readonly<Record<string, unknown>>;

const packageRoot = path.resolve(import.meta.dirname, '../../../../..');
const RULES = ['unused-prop', 'unused-option'];
const PRIVATE_APP = { name: 'app', private: true, dependencies: { react: '19.2.0' } };

function writeFiles(root: string, files: Files): void {
  for (const [name, text] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(root, name)), { recursive: true });
    writeFileSync(path.join(root, name), typeof text === 'string' ? text : JSON.stringify(text));
  }
}

export function createProject(
  files: Files,
  { manifest = PRIVATE_APP }: { manifest?: unknown } = {},
): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-unused-api-'));
  symlinkSync(path.join(packageRoot, 'node_modules'), path.join(root, 'node_modules'));
  writeFiles(root, { 'package.json': manifest, ...files });
  return root;
}

export function removeProject(root: string): void {
  rmSync(root, { recursive: true, force: true });
}

export function analyzeProject(root: string, policy: Policy = {}): Finding[] {
  return typedFindings(root, RULES, { react: { enabled: true }, ...policy });
}

export function summarize(findings: readonly Finding[]): string[] {
  return findings.map(({ rule, path: file, symbol }) => `${rule} ${file} ${String(symbol)}`);
}

export function analyzeFiles(
  files: Files,
  { manifest, policy }: { manifest?: unknown; policy?: Policy } = {},
): Finding[] {
  const root = createProject(files, { manifest });
  try {
    return analyzeProject(root, policy);
  } finally {
    removeProject(root);
  }
}

export function findingsIn(findings: readonly Finding[], folder: string): string[] {
  return summarize(findings.filter(({ path: file }) => file.startsWith(`${folder}/`)));
}
