import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { readDuplicateClassFindings } from '../../../languages/java/adapters/review-rules/duplicate-class/duplicate-classes.mts';
import { readCompleteProjects } from '../../../languages/java/adapters/review-rules/test-only/test-only-classes.mts';
import { javaFilesIn, withScratch, writeReport } from '../../java-classes/compiled-project.mts';

type Module = {
  readonly qualifier: string;
  readonly artifact: string;
  readonly depends: readonly string[];
};

const [list = '', directory = '', out = ''] = process.argv.slice(2);
const root = path.resolve(directory);
const MAIN = '/src/main/java/';
const SECTIONS = /<(parent|build|profiles|dependencyManagement|properties)>[\s\S]*?<\/\1>/gu;
const DEPENDENCY = /<dependency>([\s\S]*?)<\/dependency>/gu;
const ARTIFACT = /<artifactId>\s*([\w.-]+)\s*<\/artifactId>/u;
const NOT_AT_RUN_TIME = /<scope>\s*(?:test|provided)\s*<\/scope>|<classifier>|test-jar/u;
const files = javaFilesIn(list)
  .map((file) => path.relative(root, file).replaceAll('\\', '/'))
  .filter((file) => file.includes(MAIN));

function moduleAt(qualifier: string): Module {
  const pom = readFileSync(path.join(root, qualifier, 'pom.xml'), 'utf8').replaceAll(SECTIONS, '');
  const dependencies = [...pom.matchAll(DEPENDENCY)].map((match) => match[1] ?? '');
  return {
    qualifier,
    artifact: ARTIFACT.exec(pom.replaceAll(DEPENDENCY, ''))?.[1] ?? '',
    depends: dependencies
      .filter((dependency) => !NOT_AT_RUN_TIME.test(dependency))
      .map((dependency) => ARTIFACT.exec(dependency)?.[1] ?? ''),
  };
}

function runtimeOf(start: Module, modules: readonly Module[]): string[] {
  const found = new Set([start]);
  for (const { depends } of found) {
    for (const module of modules.filter(({ artifact }) => depends.includes(artifact))) {
      found.add(module);
    }
  }
  return [...found].slice(1).map(({ qualifier }) => qualifier);
}

function classesOf(qualifier: string): string {
  const folder = `${qualifier}${MAIN}`;
  return files
    .filter((file) => file.startsWith(folder))
    .map((file) => file.slice(folder.length, -'.java'.length).replaceAll('/', '.'))
    .join('\n');
}

withScratch((work) => {
  const modules = [...new Set(files.map((file) => file.slice(0, file.indexOf(MAIN))))]
    .filter((folder) => existsSync(path.join(root, folder, 'pom.xml')))
    .map(moduleAt);
  const projects = modules.map((module, index) => {
    const reportRoot = path.join(work, String(index));
    const manifest = { runtimeModules: runtimeOf(module, modules) };
    mkdirSync(reportRoot);
    writeFileSync(path.join(reportRoot, 'manifest.json'), JSON.stringify(manifest));
    writeFileSync(path.join(reportRoot, 'jdeps-classes.txt'), classesOf(module.qualifier));
    writeFileSync(path.join(reportRoot, 'jdeps.txt'), '');
    writeFileSync(path.join(reportRoot, 'jdeps-test.txt'), '');
    const sourceRoots = [`${module.qualifier}/src/main/java`];
    return { reportRoot, qualifier: module.qualifier, sourceRoots };
  });
  writeReport(out, readDuplicateClassFindings(root, readCompleteProjects(projects)));
});
