import { analyzedProjectRoot } from '../eslint-config/scope-support.mts';
import { policyEntries } from '../eslint-config/shipped/policy-entries.mts';

export default await policyEntries(analyzedProjectRoot(process.env), {
  environment: process.env,
  folder: import.meta.dirname,
});
