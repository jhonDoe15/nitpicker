import { reported, silent } from '../../collections/costly-forms/forms/marked-cases.mts';
import { rule } from '../stores/react-no-unstable-selector-result.mts';
import { createReactRuleTester } from '../test-support/tester.mts';

const tester = createReactRuleTester();
const redux = (what: string) => ({ messageId: 'reduxSelector', data: { what } });
const connected = (prop: string, what: string) => ({
  messageId: 'connectSelector',
  data: { prop, what },
});
const FILTERED = 'the new array from `.filter(...)`';
const MAPPED = 'the new array from `.map(...)`';

const REDUX = `import { connect, shallowEqual, useSelector } from 'react-redux';
import { createSelector } from '@reduxjs/toolkit';
const NONE = [];
`;

tester.run('react-no-unstable-selector-result: selectors with a name or a fallback', rule, {
  valid: [
    silent(
      'the fallback is a constant of the file',
      `${REDUX}export const useOrders = (id) => useSelector((state) => state.orders[id] ?? NONE);`,
    ),
    silent(
      'the named selector returns a stored list',
      `${REDUX}const selectUsers = (state) => state.users;
export const useUsers = () => useSelector(selectUsers);`,
    ),
    silent(
      'the named selector remembers its result',
      `${REDUX}const selectOpen = createSelector([(state) => state.users], (users) => users.filter(isOpen));
export const useOpen = () => useSelector(selectOpen);`,
    ),
    silent(
      'the result is compared by its parts',
      `${REDUX}const selectOpen = (state) => state.users.filter(isOpen);
export const useOpen = () => useSelector(selectOpen, shallowEqual);`,
    ),
    silent(
      'the named selector counts',
      `${REDUX}const selectCount = (state) => state.users.filter(isOpen).length;
export const useCount = () => useSelector(selectCount);`,
    ),
    silent(
      'a selector from another file is not read',
      `${REDUX}import { selectOpen } from './selectors';
export const useOpen = () => useSelector(selectOpen);`,
    ),
  ],
  invalid: [
    reported(
      'an empty list as fallback',
      `${REDUX}export const useOrders = (id) => useSelector(«(state) => state.orders[id] ?? []);`,
      redux('a new array'),
    ),
    reported(
      'an empty object as fallback in a store of Zustand',
      `import { create } from 'zustand';
const useShop = create((set) => ({ filters: undefined }));
export const useFilters = () => useShop(«(state) => state.filters || {});`,
      { messageId: 'zustandSelector', data: { what: 'a new object' } },
    ),
    reported(
      'a selector declared as a constant',
      `${REDUX}const selectOpen = (state) => state.users.filter(isOpen);
export const useOpen = () => useSelector(«selectOpen);`,
      redux(FILTERED),
    ),
    reported(
      'a selector declared as a function',
      `${REDUX}function selectNames(state) { return state.users.map((user) => user.name); }
export const useNames = () => useSelector(«selectNames);`,
      redux(MAPPED),
    ),
  ],
});

tester.run('react-no-unstable-selector-result: props picked for connect', rule, {
  valid: [
    silent(
      'connect compares the fields of the new object',
      `${REDUX}const mapState = (state, own) => ({ user: state.users[own.id], open: state.open });
export default connect(mapState)(Page);`,
    ),
    silent(
      'the list is remembered for each component',
      `${REDUX}const makeMapState = () => {
  const selectOpen = createSelector([(state) => state.users], (users) => users.filter(isOpen));
  return (state) => ({ users: selectOpen(state) });
};
export default connect(makeMapState)(Page);`,
    ),
    silent(
      'the props are compared by a function of the project',
      `${REDUX}const mapState = (state) => ({ users: state.users.filter(isOpen) });
export default connect(mapState, null, null, { areStatePropsEqual: sameUsers })(Page);`,
    ),
    silent(
      'connect of another package',
      `import { connect } from './queue';
export default connect((state) => ({ users: state.users.filter(isOpen) }))(Page);`,
    ),
  ],
  invalid: [
    reported(
      'a filtered list',
      `${REDUX}const mapState = (state) => ({ users: «state.users.filter(isOpen), open: state.open });
export default connect(mapState)(Page);`,
      connected('users', FILTERED),
    ),
    reported(
      'a list with an empty list as fallback, kept in a constant first',
      `${REDUX}function mapState(state, own) {
  const names = «own.shared ? (state.names[own.id] ?? []) : [];
  return { names };
}
export default connect(mapState)(Page);`,
      connected('names', 'a new array'),
    ),
    reported(
      'a function that makes the picking function',
      `${REDUX}function makeMapState() {
  return (state, own) => ({ names: «(state.remotes[own.id] ?? NONE).map((remote) => remote.name) });
}
export default connect(makeMapState)(Page);`,
      connected('names', MAPPED),
    ),
  ],
});
