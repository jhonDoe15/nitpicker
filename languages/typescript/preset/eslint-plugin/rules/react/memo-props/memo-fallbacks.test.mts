import { reported, silent } from '../../collections/costly-forms/forms/marked-cases.mts';
import { createReactRuleTester, filename } from '../test-support/tester.mts';
import { rule } from './react-no-unstable-memo-props.mts';

const tester = createReactRuleTester();
const ARRAY = 'array: move it to module level or build it with `useMemo`';
const EMPTY = 'array: keep the empty one at module level';
const page = (body: string) => `import { memo } from 'react';
const Row = memo(function Row(props) { return <li />; });
export function Page({ id, byId }) {
  ${body}
}`;
const unstable = (form: string) => ({
  messageId: 'unstableProps',
  data: {
    component: 'Row',
    advice: 'Pass values that stay the same between renders.',
    props: `\`tags\` (${form})`,
  },
});
const inTsx = <Case extends object>(cases: readonly Case[]) =>
  cases.map((example) => ({ ...example, filename }));

tester.run('react-no-unstable-memo-props: fallbacks on what a hook returns', rule, {
  valid: inTsx([
    silent(
      'a fallback while the data loads',
      page('const { data } = useQuery();\n  return <Row tags={data?.items ?? []} />;'),
    ),
    silent(
      'a fallback kept in a constant first',
      page(`const data = api.useItems();
  const items = data?.items;
  const tags = items || [];
  return <Row tags={tags} />;`),
    ),
    silent(
      'an empty branch while the data loads',
      page('const { data } = useQuery();\n  return <Row tags={data ? data.items : []} />;'),
    ),
  ]),
  invalid: inTsx([
    reported(
      'a lookup by a changing key in what a hook returns',
      page('const tags = useTags();\n  return «<Row tags={tags[id] ?? []} />;'),
      unstable(EMPTY),
    ),
    reported(
      'a fallback on a prop',
      page('return «<Row tags={byId?.tags ?? []} />;'),
      unstable(EMPTY),
    ),
    reported(
      'a list built from what a hook returns',
      page(
        'const { data } = useQuery();\n  return «<Row tags={data?.items.filter(Boolean) ?? []} />;',
      ),
      unstable(ARRAY),
    ),
  ]),
});
