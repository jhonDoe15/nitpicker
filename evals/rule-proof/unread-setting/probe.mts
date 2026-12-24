import { spawnSync } from 'node:child_process';
import { globSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fieldOf, listOf, parseJson } from '../../../shared/values/readers.mts';
import { indexBuild } from '../../../languages/java/builds/build-index/index-run.mts';
import { buildIndexFindings } from '../../../languages/java/builds/build-index/rows/index-rows.mts';

const SOURCE_ROOT = 'src/main/java';
const RULE = 'unread-setting';
const [directory = '', classpath = '', out = ''] = process.argv.slice(2);
const projectRoot = path.resolve(directory);
const scratch = mkdtempSync(path.join(tmpdir(), 'nitpicker-unread-setting-'));

function compile(files: readonly string[]): string {
  const classes = path.join(scratch, 'classes');
  mkdirSync(classes);
  const lombok = classpath.split(path.delimiter).filter((jar) => jar.includes('lombok'));
  const processors = lombok.length === 0 ? ['-proc:none'] : ['-processorpath', lombok.join(':')];
  const options = ['-nowarn', '-parameters', '-g', '-d', classes, '-cp', classpath, ...processors];
  const run = spawnSync('javac', [...options, ...files], { cwd: projectRoot, encoding: 'utf8' });
  if (run.status !== 0) {
    throw new Error(run.stderr);
  }
  return classes;
}

try {
  const files = globSync(`**/${SOURCE_ROOT}/**/*.java`, { cwd: projectRoot });
  const roots = files.map((file) => file.slice(0, file.indexOf(SOURCE_ROOT) + SOURCE_ROOT.length));
  const report = path.join(scratch, 'build-index.json');
  const main = {
    role: 'main' as const,
    classes: [compile(files)],
    sources: [...new Set(roots)].map((root) => path.join(projectRoot, root)),
    generated: [],
  };
  const module = { id: 'all', needs: [], published: false, sets: [main], resources: [] };
  indexBuild({ planned: [module], modules: [module], report }, process.env);
  const [indexed] = listOf(fieldOf(parseJson(readFileSync(report, 'utf8')), 'modules'));
  if (indexed === undefined || fieldOf(indexed, 'unknown') !== null) {
    throw new Error(`the module was not read whole: ${JSON.stringify(indexed)}`);
  }
  const findings = buildIndexFindings({ projectRoot, report })
    .filter((finding) => finding.rule === RULE)
    .map((finding) => ({
      file: finding.path,
      rule: RULE,
      line: finding.location?.line ?? 0,
      column: 0,
      message: finding.message,
    }));
  writeFileSync(out, JSON.stringify({ findings }));
} finally {
  rmSync(scratch, { recursive: true, force: true });
}
