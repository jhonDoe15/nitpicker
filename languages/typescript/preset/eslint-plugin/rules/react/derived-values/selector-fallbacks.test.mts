import {
  reported,
  silent,
} from '../../collections/costly-forms/forms/test-support/marked-cases.mts';
import { rule } from '../stores/react-no-unstable-selector-result.mts';
import { createReactRuleTester, filename } from '../test-support/tester.mts';

const tester = createReactRuleTester();
const REDUX = `import { connect, useSelector } from 'react-redux';
`;

tester.run('react-no-unstable-selector-result: which fallbacks are read', rule, {
  valid: [
    silent(
      'the fallback follows a selector function',
      `${REDUX}export const useUsers = () => useSelector((state) => selectUsers(state) || []);`,
    ),
    silent(
      'a property read with a written name is a plain path',
      `${REDUX}export const useUsers = () => useSelector((state) => state['users'] ?? []);`,
    ),
    silent(
      'a property of what a selector function returns',
      `${REDUX}export const useRights = () => useSelector((state) => getApp(state)?.rights ?? []);`,
    ),
    silent(
      'a written key',
      `${REDUX}export const useFlags = () => useSelector((state) => state.items.get('fixed') ?? []);`,
    ),
    silent(
      'a constant key',
      `${REDUX}const SLICE = 'features/base';
export const useBase = () => useSelector((state) => state[SLICE] || {});`,
    ),
    silent(
      'an empty list in a branch',
      `${REDUX}export const useList = () => useSelector((state) => (state.on ? state.list : []));`,
    ),
    silent(
      'an empty list in an early return',
      `${REDUX}export const useList = () =>
  useSelector((state) => {
    if (!state.on) return [];
    return state.list;
  });`,
    ),
    silent(
      'empty lists in the early return of mapState',
      `${REDUX}function mapState(state) {
  if (!state.channel) return { members: [], channel: {} };
  return { members: state.members };
}
export default connect(mapState)(Page);`,
    ),
    silent(
      'connect that renders on every change anyway',
      `${REDUX}const mapState = (state) => ({ users: state.users.filter(isOpen) });
export default connect(mapState, null, null, { pure: false })(Page);`,
    ),
  ],
  invalid: [
    reported(
      'a lookup by key may find nothing',
      `${REDUX}export const useTags = (id) => useSelector(«(state) => state.tags.get(id) ?? []);`,
      { messageId: 'reduxSelector', data: { what: 'a new array' } },
    ),
    reported(
      'an index may find nothing',
      `${REDUX}export const useTags = (id) => useSelector(«(state) => state.tags[id] || {});`,
      { messageId: 'reduxSelector', data: { what: 'a new object' } },
    ),
    reported(
      'a property of a looked up entry',
      `${REDUX}export const useTags = (id) => useSelector(«(state) => state.byId[id]?.tags ?? []);`,
      { messageId: 'reduxSelector', data: { what: 'a new array' } },
    ),
    reported(
      'a key looked up in what a selector function returns',
      `${REDUX}export const useTags = (id) => useSelector(«(state) => getAll(state)[id] ?? []);`,
      { messageId: 'reduxSelector', data: { what: 'a new array' } },
    ),
    reported(
      'a lookup kept in a constant first',
      `${REDUX}export const useTags = (id) =>
  useSelector(«(state) => {
    const entry = state.byId[id];
    return entry?.tags ?? [];
  });`,
      { messageId: 'reduxSelector', data: { what: 'a new array' } },
    ),
    reported(
      'a branch that builds a list',
      `${REDUX}export const useOpen = () => useSelector(«(state) => (state.on ? state.list.filter(isOpen) : state.list));`,
      { messageId: 'reduxSelector', data: { what: 'the new array from `.filter(...)`' } },
    ),
  ],
});

const selector = (body: string) =>
  `${REDUX}export const useIt = () => useSelector((state) => ${body});`;
const connected = (picked: string, rest = '') => `${REDUX}declare const KEY: string;
const mapState = (state) => ${picked};
export default connect(mapState${rest})(View);`;
const local = (body: string) => `${REDUX}const mapState = (state) => { ${body} };
export default connect(mapState)(View);`;
const flagged = (code: string) => ({ code, filename, errors: 1 });
const quiet = (code: string) => ({ code, filename });

tester.run('react-no-unstable-selector-result: how a key and a picked prop are written', rule, {
  valid: [
    quiet(selector('state[`fixed`] ?? []')),
    quiet(selector('globalThing || []')),
    quiet(selector('state[window] ?? []')),
    quiet(`${REDUX}declare const KEY: string;
export const useIt = () => useSelector((state) => state[KEY] ?? []);`),
    quiet(selector('{ const a = a; return a ?? []; }')),
    quiet(selector('(state.a ? 1 : 2) ?? []')),
    quiet(selector('(state.byId[state.id] ?? state.other) ?? []')),
    quiet(connected('({ [state.key]: state.list.filter(Boolean) })')),
    quiet(connected('({ 1: [], ...state.rest, get size() { return 1; } })')),
    quiet(connected('({ rows: state.rows.filter(Boolean) })', ', null, mergeProps')),
    quiet(connected('({ rows: state.rows })')),
    quiet(connected('({ rows: window })')),
    quiet(connected('state.rows')),
    quiet(`${REDUX}export default connect(unknownPicker)(View);`),
    quiet(local('declare const rows: Row[]; return { rows };')),
  ],
  invalid: [
    flagged(selector('(state.a && state[state.id]) ?? []')),
    flagged(connected("({ 'a-b': state.rows.filter(Boolean) })")),
    flagged(connected('(state.on && { rows: state.rows.filter(Boolean) })')),
    flagged(connected('(state.on ? { rows: state.rows.filter(Boolean) } : {})')),
    flagged(local('const rows = state.rows.filter(Boolean); return { a: rows, b: rows };')),
  ],
});

tester.run('react-no-unstable-selector-result: a key held in a local constant', rule, {
  valid: [quiet(selector("{ const key = 'a'; return state[key] ?? []; }"))],
  invalid: [],
});

tester.run(
  'react-no-unstable-selector-result: a picked prop read from a destructured constant',
  rule,
  {
    valid: [quiet(local('const { rows } = state; return { rows };'))],
    invalid: [],
  },
);

tester.run('react-no-unstable-selector-result: a picked prop read from a changing name', rule, {
  valid: [quiet(local('let rows = []; return { rows };'))],
  invalid: [],
});
