import { namedErrorProject } from '../../../test-support/projects/typed-ts-project.mts';
import { rule } from '../../signatures/no-parameter-mutation.mts';

const { tester, typed } = namedErrorProject('nitpicker-caller-objects-', 'parameterMutation');
const assigned = namedErrorProject('nitpicker-caller-assigned-', 'propertyWrite');

const BUFFER = 'declare class Buffer { write(text: string): void; toString(): string; }\n';

tester.run('no-parameter-mutation with caller object types', rule, {
  valid: [
    typed('export function set<T>(value: T) { Object.assign(value as T & object, { id: 1 }); }'),
    typed('export function set<T>(value: T) { Object.assign(value, { id: 1 }); }'),
    typed(`${BUFFER}export function read(buffer: Buffer) { return buffer.toString(); }`),
    typed('export class A { #run() {} static go(other: A) { other.#run(); } }'),
    typed(
      'export function set(value: Partial<Intl.NumberFormatOptions>) { Object.assign(value, {}); }',
    ),
  ],
  invalid: [
    typed(`${BUFFER}export function fill(buffer: Buffer) { buffer.write("x"); }`, 'buffer.write'),
  ],
});

assigned.tester.run('no-parameter-mutation assigning into caller objects', rule, {
  valid: [],
  invalid: [
    assigned.typed(
      'export namespace settings { export let size = 1; }\nexport function grow(target: typeof settings) { target.size = 2; }',
      'target.size',
    ),
    assigned.typed(
      'type Mine = { id: string; name: string }; export function set(value: Pick<Mine, "id">) { Object.assign(value, { id: "x" }); }',
      'Object.assign(value, …)',
    ),
  ],
});
