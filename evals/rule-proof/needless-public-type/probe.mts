import path from 'node:path';
import { readNeedlessPublicTypeFindings } from '../../../languages/java/adapters/review-rules/needless-public/needless-public-types.mts';
import { compiledProject, withScratch, writeReport } from '../../java-classes/compiled-project.mts';

const [list = '', classpath = '', directory = '', out = ''] = process.argv.slice(2);

withScratch((work) => {
  const project = compiledProject(work, { list, classpath, directory });
  writeReport(
    out,
    readNeedlessPublicTypeFindings(path.resolve(directory), {
      projects: [project],
      unseenModules: false,
    }),
  );
});
