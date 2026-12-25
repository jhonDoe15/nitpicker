import {
  reported,
  silent,
} from '../../collections/costly-forms/forms/test-support/marked-cases.mts';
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

const rendered = (body: string) => ({ code: page(body), filename });
const reportedOnce = (body: string) => ({ code: page(body), filename, errors: 1 });

tester.run('react-no-unstable-memo-props: how a hook value reaches a fallback', rule, {
  valid: [
    rendered(
      'const data = useData();\n  return <Row tags={data === undefined ? [] : data.tags} />;',
    ),
    rendered('const data = useData();\n  return <Row tags={!data ? [] : data.tags} />;'),
    rendered('const data = api.items.useQuery();\n  return <Row tags={data.tags ?? []} />;'),
  ],
  invalid: [
    reportedOnce('const data = useData();\n  return <Row tags={pick(data) ? data.tags : []} />;'),
    reportedOnce('return <Row tags={(() => id)() ?? []} />;'),
    reportedOnce('const a = a;\n  return <Row tags={a ?? []} />;'),
    reportedOnce('return <Row tags={pick(id) ?? []} />;'),
    reportedOnce('return <Row tags={window ?? []} />;'),
    reportedOnce('return <Row tags={Object.fromEntries(byId)} />;'),
  ],
});

tester.run('react-no-unstable-memo-props: a guard of two conditions', rule, {
  valid: [
    rendered('const data = useData();\n  return <Row tags={data && data.ok ? data.tags : []} />;'),
  ],
  invalid: [],
});

tester.run('react-no-unstable-memo-props: a constant with no value in the file', rule, {
  valid: [rendered('declare const tags: string[];\n  return <Row tags={tags} />;')],
  invalid: [],
});

const usesPrivate = `import { memo } from 'react';
const Row = memo(function Row(props) { return <li />; });
export class Page {
  #useThing() {}
  build() {
    return function Inner() {
      const value = this.#useThing();
      return <Row tags={value || []} />;
    };
  }
}`;

tester.run('react-no-unstable-memo-props: which calls on a member count as a hook', rule, {
  valid: [],
  invalid: [
    reportedOnce('return <Row tags={hooks[id]() || []} />;'),
    { code: usesPrivate, filename, errors: 1 },
  ],
});
tester.run('react-no-unstable-memo-props: a computed member named like a hook', rule, {
  valid: [rendered('return <Row tags={hooks[useIt]() || []} />;')],
  invalid: [],
});
