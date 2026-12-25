import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import {
  startIndexBuild,
  type IndexModule,
} from '../../../languages/java/builds/build-index/index-run.mts';
import { buildIndexFindings } from '../../../languages/java/builds/build-index/rows/index-rows.mts';
import { fieldOf, listOf, parseJson } from '../../../shared/values/readers.mts';
import {
  compiledProject,
  holdsSeveralModules,
  releasedModules,
  withScratch,
  writeReport,
  type CompiledProject,
} from '../../java-classes/compiled-project.mts';

const RULE = 'unused-method';
const [list = '', classpath = '', directory = '', out = ''] = process.argv.slice(2);
const projectRoot = path.resolve(directory);

function inside(folders: readonly string[]): string[] {
  return folders.map((folder) => path.join(projectRoot, folder));
}

function moduleOf(project: CompiledProject): IndexModule {
  const sets = [
    { role: 'main' as const, classes: [project.classes], sources: inside(project.sourceRoots) },
    {
      role: 'test' as const,
      classes: [project.testClasses],
      sources: inside(project.testSourceRoots),
    },
  ];
  return {
    id: project.qualifier,
    needs: [],
    published: false,
    sets: sets
      .filter(({ classes }) => classes.some((folder) => existsSync(folder)))
      .map((set) => ({ ...set, generated: [] })),
    resources: inside(project.resourceRoots),
  };
}

withScratch((work) => {
  const inputs = { list, classpath, directory };
  const released = holdsSeveralModules(list) ? releasedModules(work, inputs) : [];
  const projects = released.length > 0 ? released : [compiledProject(work, inputs)];
  const modules = projects.map(moduleOf);
  const report = path.join(work, 'build-index.json');
  startIndexBuild({ planned: modules, modules, report }, process.env)();
  const read = listOf(fieldOf(parseJson(readFileSync(report, 'utf8')), 'modules'));
  const unread = read.filter((module) => fieldOf(module, 'unknown') !== null);
  if (read.length !== modules.length || unread.length > 0) {
    throw new Error(`some modules were not read whole: ${JSON.stringify(unread)}`);
  }
  const found = buildIndexFindings({ projectRoot, report }).filter(({ rule }) => rule === RULE);
  writeReport(
    out,
    found.map((finding) => ({ ...finding, location: { line: finding.location?.line ?? 0 } })),
  );
});
