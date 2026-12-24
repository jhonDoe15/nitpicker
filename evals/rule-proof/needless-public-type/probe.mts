import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { readNeedlessPublicTypeFindings } from '../../../languages/java/adapters/review-rules/needless-public/needless-public-types.mts';

const [list = '', classpath = '', directory = '', out = ''] = process.argv.slice(2);
const root = path.resolve(directory);
const files = readFileSync(list, 'utf8')
  .split('\n')
  .filter((file) => file.endsWith('.java'));
const work = mkdtempSync(path.join(tmpdir(), 'nitpicker-needless-public-'));
const report = path.join(work, 'report');

function rootsOf(set: string): string[] {
  const marker = `src/${set}/java/`;
  return [
    ...new Set(
      files
        .filter((file) => file.includes(marker))
        .map((file) => path.relative(root, file.slice(0, file.indexOf(marker) + marker.length))),
    ),
  ];
}

function compiled(
  set: string,
  onPath: string,
): { readonly folder: string; readonly edges: string } {
  const folder = path.join(work, set);
  const sources = files.filter((file) => file.includes(`src/${set}/java/`));
  mkdirSync(folder, { recursive: true });
  if (sources.length === 0) {
    return { folder, edges: '' };
  }
  const options = ['-proc:none', '-parameters', '-nowarn', '-cp', onPath, '-d', folder];
  execFileSync('javac', [...options, ...sources], { stdio: ['ignore', 'ignore', 'inherit'] });
  const edges = execFileSync('jdeps', ['-verbose:class', '-filter:none', folder], {
    encoding: 'utf8',
    maxBuffer: 1 << 28,
  });
  return { folder, edges };
}

try {
  mkdirSync(report, { recursive: true });
  const main = compiled('main', classpath);
  const test = compiled('test', [main.folder, classpath].join(path.delimiter));
  const classes = execFileSync('jdeps', ['-verbose:class', '-filter:none', main.folder], {
    encoding: 'utf8',
    maxBuffer: 1 << 28,
  });
  const names = [...classes.matchAll(/^ +(\S+) +->/gmu)].map((match) => match[1] ?? '');
  writeFileSync(path.join(report, 'jdeps.txt'), main.edges);
  writeFileSync(path.join(report, 'jdeps-test.txt'), test.edges);
  writeFileSync(path.join(report, 'jdeps-classes.txt'), [...new Set(names)].join('\n'));
  const project = {
    reportRoot: report,
    qualifier: '',
    sourceRoots: rootsOf('main'),
    testSourceRoots: rootsOf('test'),
    resourceRoots: ['src/main/resources'],
  };
  const found = readNeedlessPublicTypeFindings(root, {
    projects: [project],
    unseenModules: false,
  });
  const findings = found.map((finding) => ({
    file: finding.path,
    rule: finding.rule,
    line: finding.location.line,
    column: 1,
    message: finding.message,
  }));
  writeFileSync(out, JSON.stringify({ findings }));
} finally {
  rmSync(work, { recursive: true, force: true });
}
