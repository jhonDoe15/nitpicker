import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from '../../async/timeout-abandons-operation.mts';

const tester = typescriptRuleTester();
const abandoned = (operation: string) => [
  {
    messageId: 'noSignal',
    data: { timeout: '`rejectAfter(...)`', operation, parameter: '' },
  },
];

const REJECT_AFTER =
  'const rejectAfter = (ms) => new Promise((_, reject) => setTimeout(() => reject(new Error("timeout")), ms));\n';
const GOT = `${REJECT_AFTER}import got from "got"; const client = got.extend({}); `;
const race = (operation: string) => `Promise.race([${operation}, rejectAfter(10)])`;

tester.run('timeout-abandons-operation leaves HTTP client calls to require-http-timeout', rule, {
  valid: [`${GOT}export const run = (url) => ${race('client.get(url)')};`],
  invalid: [
    {
      code: `${GOT}export const run = (url) => ${race('client.paginate(url)')};`,
      errors: abandoned('client.paginate'),
    },
    {
      code: `${REJECT_AFTER}const client = makeClient(); export const run = (url) => ${race('client.get(url)')};`,
      errors: abandoned('client.get'),
    },
    {
      code: `${REJECT_AFTER}export const run = (services, url) => ${race('services.client.get(url)')};`,
      errors: abandoned('services.client.get'),
    },
  ],
});
