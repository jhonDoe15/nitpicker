import { reported, silent } from '../../collections/costly-forms/forms/marked-cases.mts';
import { rule } from '../stores/react-no-unstable-selector-result.mts';
import { createReactRuleTester } from '../test-support/tester.mts';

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
