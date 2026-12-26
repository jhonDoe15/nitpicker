import path from 'node:path';
import { readCompleteProjects } from '../../../languages/java/adapters/review-rules/test-only/test-only-classes.mts';
import { readUnusedClassFindings } from '../../../languages/java/adapters/review-rules/unused-class/unused-classes.mts';
import { wholeBuild } from '../../../languages/java/adapters/review-rules/whole-build/whole-build.mts';
import {
  compiledProject,
  holdsSeveralModules,
  releasedModules,
  withScratch,
  writeReport,
} from '../../java-classes/compiled-project.mts';

const [list = '', classpath = '', directory = '', out = ''] = process.argv.slice(2);

withScratch((work) => {
  const inputs = { list, classpath, directory };
  const projects = holdsSeveralModules(list)
    ? releasedModules(work, inputs)
    : [compiledProject(work, inputs)];
  const build = wholeBuild(path.resolve(directory), readCompleteProjects(projects));
  writeReport(out, readUnusedClassFindings(build, { projects, unseenModules: false }));
});
