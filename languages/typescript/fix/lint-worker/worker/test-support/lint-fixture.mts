import { fieldOf, listOf, parseJson } from '../../../../../../shared/values/readers.mts';

export const NO_VAR_CONFIG =
  "export default [{ files: ['**/*.js'], rules: { 'no-var': 'error' } }];\n";

export function ruleIdsOf(stdout: string): readonly (readonly unknown[])[] {
  return listOf(parseJson(stdout)).map((result) =>
    listOf(fieldOf(result, 'messages')).map((message) => fieldOf(message, 'ruleId')),
  );
}
