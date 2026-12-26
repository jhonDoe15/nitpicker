import { typedIoProject } from '../../../../test-support/projects/typed-io-project.mts';
import { ORM_PACKAGES } from '../../../../test-support/projects/orm/orm-stubs.mts';

const HEADER = [
  "import { Repository } from 'typeorm';",
  "import { Order } from './store';",
  'declare const orderRepo: Repository<Order>;',
  '',
].join('\n');

const { tester, typed } = typedIoProject(
  'existence-shapes',
  'export class Order { id = 0; }',
  {},
  ORM_PACKAGES,
);
const code = (body: string) => `${HEADER}export async function run() { ${body} }`;
const declined = (body: string) => ({ ...typed(code(body)), errors: [{ messageId: 'existence' }] });

tester.run('no-whole-rows-for-one-value declined rewrites', {
  valid: [],
  invalid: [
    declined('return (await orderRepo["findOne"]({ where: { id: 1 } })) !== null;'),
    declined('return (await orderRepo.findOne({ where: { id: 1 } })) /* found */ !== null;'),
    declined(
      'const row = await orderRepo.findOne({ where: { id: 1 } }); return row /* found */ !== null;',
    ),
  ],
});
