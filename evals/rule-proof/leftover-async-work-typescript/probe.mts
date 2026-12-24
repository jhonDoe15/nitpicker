import { execFileSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';

export type Row = readonly [string, string, number, number, string];

const RULE = '_LeftoverWork';
const TEST_FILE =
  /(?:^|\/)(?:test|tests|__tests__|__mocks__|test-support|e2e|fixtures)\/|\.(?:test|spec)\./u;
const DEFAULT_CONFIG = {
  compilerOptions: {
    strict: true,
    target: 'es2022',
    module: 'esnext',
    moduleResolution: 'bundler',
    noEmit: true,
  },
};

export function probe(
  root: string,
  files: readonly string[],
  engine: string,
  compiler: string,
): Row[] {
  const scratch = mkdtempSync(path.join(tmpdir(), 'leftover-probe-'));
  const own = path.join(root, 'tsconfig.json');
  const project = existsSync(own) ? own : path.join(root, 'tsconfig.leftover.json');
  if (project !== own) {
    writeFileSync(project, JSON.stringify({ ...DEFAULT_CONFIG, files }));
  }
  const listing = path.join(scratch, 'tests.tsv');
  const sources = files.map(
    (file) => `${TEST_FILE.test(file) ? '1' : '0'}\t${path.join(root, file)}`,
  );
  writeFileSync(listing, `${root}\n${sources.join('\n')}\n`);
  const list = path.join(scratch, 'files.tsv');
  writeFileSync(
    list,
    files.map((file) => `${path.join(root, file)}\t${file}\t${RULE}.tests=${listing}`).join('\n'),
  );
  try {
    const output = execFileSync(
      engine,
      [
        'typescript-lint',
        '--format',
        'legacy',
        '--rules',
        RULE,
        '--files',
        list,
        '--compiler',
        compiler,
        '--project',
        project,
      ],
      { maxBuffer: 1 << 28, encoding: 'utf8' },
    );
    return JSON.parse(output) as Row[];
  } finally {
    rmSync(scratch, { recursive: true });
    if (project !== own) {
      rmSync(project);
    }
  }
}

if (import.meta.main) {
  const [root = '.', list = '', out = ''] = process.argv.slice(2);
  const repository = path.resolve(import.meta.dirname, '../../..');
  const engine =
    process.env['NITPICKER_ENGINE'] ??
    path.join(repository, 'engine/target/release/nitpicker-engine');
  const native = `typescript-${process.platform}-${process.arch}`;
  const compiler = path.join(
    repository,
    'node_modules/@typescript',
    native,
    'lib',
    process.platform === 'win32' ? 'tsc.exe' : 'tsc',
  );
  const files = readFileSync(list, 'utf8')
    .split('\n')
    .filter((file) => file !== '' && !file.endsWith('.json'));
  const rows = probe(path.resolve(root), files, engine, compiler);
  const unanswered = rows.find(([, rule]) => rule.startsWith('!'));
  if (unanswered !== undefined) {
    throw new Error(`${unanswered[0]} was not answered: ${unanswered[4]}`);
  }
  const findings = rows.map(([file, rule, line, column, message]) => ({
    file,
    rule: rule.replace('nitpicker/', ''),
    line,
    column,
    message,
  }));
  writeFileSync(out, JSON.stringify({ findings }));
}
