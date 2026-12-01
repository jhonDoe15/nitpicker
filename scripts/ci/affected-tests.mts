import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { main } from './selector/cli.mts';

export {
  LANGUAGES,
  loadAreas,
  type Areas,
  type Language,
  type Options,
  type Rule,
} from './selector/areas.mts';
export {
  type ComputedImportAudit,
  unaccountedFiles,
  unaccountedIn,
  unreviewedComputedImports,
  unreviewedIn,
} from './selector/audit.mts';
export {
  type Model,
  createModel,
  dependenciesIn,
  dependenciesOf,
  testFilesOf,
} from './selector/model.mts';
export { type SelectOptions, type Selection, select, selectIn } from './selector/select.mts';

if (
  process.argv[1] !== undefined &&
  import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href
) {
  process.exitCode = await main(process.argv.slice(2), process.stdout, process.env);
}
