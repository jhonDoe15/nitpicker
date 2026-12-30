import { scriptTolerantParser } from '../../syntax/diagnostics/script-parser.mts';
import { analyzedProjectRoot } from '../scope-support.mts';
import { policyEntries } from '../shipped/policy-entries.mts';
import { standardsRequest } from '../shipped/policy-request.mts';

const entries = await policyEntries(
  analyzedProjectRoot(process.env),
  { environment: process.env, folder: import.meta.dirname },
  (_root, environment) => standardsRequest(environment),
);

export default [...entries, { languageOptions: { parser: scriptTolerantParser } }];
