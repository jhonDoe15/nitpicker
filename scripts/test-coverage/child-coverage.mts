import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { mergeProcessCovs } from '@bcoe/v8-coverage';
import { ranInsideVitest } from './coverage-provider.mts';
import { writeV8Coverage } from '../../languages/typescript/adapters/test-runners/v8-coverage/v8-coverage.mts';
import { mergedCoverage } from '../../languages/typescript/adapters/test-runners/v8-coverage/merge-coverage.mts';

const root = path.resolve(import.meta.dirname, '..', '..');
const [output = '', ...command] = process.argv.slice(2);
const raw = path.resolve(output, 'raw');
const compact = path.resolve(output, 'compact');
const sources = new Set(
  execFileSync('git', ['ls-files', 'core', 'languages', 'shared', 'scripts'], { cwd: root, encoding: 'utf8' })
    .split('\n')
    .filter((file) => /\.[cm]?[jt]s$/u.test(file) && !/\.test\.|\/fixtures\/|\.d\.ts$/u.test(file))
    .map((file) => path.join(root, file)),
);
const wanted = new Set([...sources].map((file) => pathToFileURL(file).href));
let merged: any = { result: [] };

const lengths = new Map<string, number>();

function ran(script: any): boolean {
  const known = lengths.get(script.url) ?? readFileSync(new URL(script.url), 'utf8').length;
  lengths.set(script.url, known);
  return !ranInsideVitest(script) && script.functions[0]?.ranges[0]?.endOffset === known;
}

function fold(settledMs: number): void {
  for (const name of existsSync(raw) ? readdirSync(raw) : []) {
    const file = path.join(raw, name);
    if (Date.now() - statSync(file).mtimeMs < settledMs) continue;
    try {
      const taken = JSON.parse(readFileSync(file, 'utf8'));
      const result = taken.result.filter((script: any) => wanted.has(script.url) && ran(script));
      merged = mergeProcessCovs([merged, { result }]);
    } catch (error) {
      console.warn(`child coverage: skipped ${name}: ${String(error)}`);
    }
    rmSync(file, { force: true });
  }
}

mkdirSync(raw, { recursive: true });
const child = spawn(command[0] ?? '', command.slice(1), {
  cwd: root,
  stdio: 'inherit',
  env: { ...process.env, NODE_V8_COVERAGE: raw },
});
const timer = setInterval(() => fold(15_000), 10_000);
const [code] = await once(child, 'close');
clearInterval(timer);
fold(0);

mkdirSync(compact, { recursive: true });
writeFileSync(path.join(compact, 'merged.json'), JSON.stringify(merged));
const executed = merged.result.map((script: any) => new URL(script.url).pathname);
const childFile = path.join(output, 'child-coverage.json');
await writeV8Coverage({
  coverageDirectory: compact,
  sourcesDirectory: undefined,
  sourceFiles: executed,
  outputFile: childFile,
});
const total: Record<string, any> = JSON.parse(readFileSync(childFile, 'utf8'));
const inProcess = path.join(output, 'coverage', 'coverage-final.json');
if (existsSync(inProcess)) {
  for (const [file, data] of Object.entries<any>(JSON.parse(readFileSync(inProcess, 'utf8')))) {
    total[file] = mergedCoverage(total[file], data);
  }
}
writeFileSync(path.join(output, 'e2e-coverage.json'), JSON.stringify(total));
rmSync(compact, { recursive: true });
rmSync(raw, { recursive: true, force: true });
rmSync(childFile);
process.exitCode = typeof code === 'number' ? code : 1;
