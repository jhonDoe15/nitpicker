import { effects, effectsProbe } from './test-support/effects-probe.mts';
import { typedIoProject } from '../../../test-support/projects/typed-io-project.mts';

const QUERY = 'return pool.query("select 1");';

const STORE = [
  "import { Pool } from 'pg';",
  'export const pool = new Pool();',
  'export interface Signature { find: () => Promise<unknown> }',
  `export class SignatureImpl implements Signature { find = () => { ${QUERY} }; }`,
  'export abstract class Method { abstract find(): Promise<unknown>; }',
  `export class MethodImpl extends Method { async find() { ${QUERY} } }`,
  'export abstract class Field { abstract find: () => Promise<unknown>; }',
  `export class FieldImpl extends Field { find = async () => { ${QUERY} }; }`,
  `export async function lookup() { ${QUERY} }`,
  'export interface Shorthand { lookup(): Promise<unknown> }',
  'export const shorthand: Shorthand = { lookup };',
  'export interface Dangling { missing(): Promise<unknown> }',
  'export const dangling: Dangling = { missing };',
  'export interface Absent { find(): Promise<unknown> }',
  'export const absent: Absent = {};',
  'export class Forgetful implements Absent {}',
  'export interface Arrow { find(): Promise<unknown> }',
  `export const makeArrow = (): Arrow => ({ find: async () => { ${QUERY} } });`,
  'export interface Cast { find(): Promise<unknown> }',
  `export const cast: Cast = ({ find: async () => { ${QUERY} } } as Cast);`,
  'export interface Later { find(): Promise<unknown> }',
  'export let later: Later;',
  'export const copied: Later = later;',
  'export class Real { async find() { return 1; } }',
  'export interface Twice { find(): Promise<unknown> }',
  `export class FirstTwice implements Twice { async find() { ${QUERY} } }`,
  `export class SecondTwice implements Twice { async find() { ${QUERY} } }`,
  'export default makeClient();',
  'declare function makeClient(): () => Promise<void>;',
  'export declare namespace Wrapped { function run(): Promise<void>; }',
].join('\n');

const { tester, typed } = typedIoProject('implementations', STORE);

const HEADER = [
  "import client, * as store from './store';",
  'declare const signature: store.Signature;',
  'declare const method: store.Method;',
  'declare const field: store.Field;',
  'declare const shorthand: store.Shorthand;',
  'declare const dangling: store.Dangling;',
  'declare const absent: store.Absent;',
  'declare const arrow: store.Arrow;',
  'declare const cast: store.Cast;',
  'declare const twice: store.Twice;',
  'declare const later: store.Later;',
  '',
].join('\n');

function run(body: string) {
  return typed(`${HEADER}export async function run() { ${body} }`);
}

function reaches(body: string, path: string) {
  return { ...run(body), errors: effects('', ['database', path]).errors };
}

const POOL = 'which calls `pool.query()`';

tester.runWithoutEngine('calls through an interface or abstract member', effectsProbe, {
  valid: [
    run('await dangling.missing();'),
    run('await absent.find();'),
    run('await later.find();'),
    run('await client();'),
    run('await store.Wrapped.run();'),
  ],
  invalid: [
    reaches('await signature.find();', `\`signature.find()\`, ${POOL}`),
    reaches('await method.find();', `\`method.find()\`, ${POOL}`),
    reaches('await field.find();', `\`field.find()\`, ${POOL}`),
    reaches('await shorthand.lookup();', `\`shorthand.lookup()\`, ${POOL}`),
    reaches('await arrow.find();', `\`arrow.find()\`, ${POOL}`),
    reaches('await twice.find();', `\`twice.find()\`, ${POOL}`),
    reaches('await cast.find();', `\`cast.find()\`, ${POOL}`),
  ],
});
