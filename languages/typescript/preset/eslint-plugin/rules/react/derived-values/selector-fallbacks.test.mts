import { reported, silent } from '../../collections/costly-forms/forms/marked-cases.mts';
import { rule } from '../stores/react-no-unstable-selector-result.mts';
import { createReactRuleTester } from '../test-support/tester.mts';

const tester = createReactRuleTester();
const REDUX = `import { connect, useSelector } from 'react-redux';
`;

tester.run('react-no-unstable-selector-result: fallbacks behind a call', rule, {
  valid: [
    silent(
      'the fallback follows a selector function',
      `${REDUX}export const useUsers = () => useSelector((state) => selectUsers(state) || []);`,
    ),
    silent(
      'the picked prop follows a selector function',
      `${REDUX}const mapState = (state) => ({ users: Selectors.getUsers(state) ?? {} });
export default connect(mapState)(Page);`,
    ),
  ],
  invalid: [
    reported(
      'a lookup by key may find nothing',
      `${REDUX}export const useTags = (id) => useSelector(«(state) => state.tags.get(id) ?? []);`,
      { messageId: 'reduxSelector', data: { what: 'a new array' } },
    ),
  ],
});
