import {
  reported,
  silent,
} from '../../collections/costly-forms/forms/test-support/marked-cases.mts';
import { rule } from '../memo-props/react-no-unstable-memo-props.mts';
import { createReactRuleTester, filename } from '../test-support/tester.mts';

const tester = createReactRuleTester();
const ARRAY = 'array: move it to module level or build it with `useMemo`';
const EMPTY = 'array: keep the empty one at module level';

const imports = `import { memo, useMemo } from 'react';
const Row = memo(function Row(props) { return <li />; });
const Plain = (props) => <li />;
const NONE = [];
`;
const unstable = (name: string, form = ARRAY) => ({
  messageId: 'unstableProps',
  data: {
    component: 'Row',
    advice: 'Pass values that stay the same between renders.',
    props: `\`${name}\` (${form})`,
  },
});
const page = (body: string) => `${imports}export function Page({ user, tags, limit }) {
  ${body}
}`;

const inTsx = <Case extends object>(cases: readonly Case[]) =>
  cases.map((example) => ({ ...example, filename }));

tester.run('react-no-unstable-memo-props: lists worked out while rendering', rule, {
  valid: inTsx([
    silent(
      'the list is kept by useMemo',
      page(`const shown = useMemo(() => tags.filter((tag) => tag.open), [tags]);
  return <Row user={user} tags={shown} />;`),
    ),
    silent(
      'the component is not memoised',
      page(`const shown = tags.filter((tag) => tag.open);
  return <Plain tags={shown} />;`),
    ),
    silent(
      'the fallback is a constant of the file',
      page('return <Row user={user} tags={tags ?? NONE} />;'),
    ),
    silent(
      'the list becomes a text or number again',
      page(`const text = tags.map((tag) => tag.name).join(', ');
  return <Row text={text} count={tags.filter((tag) => tag.open).length} />;`),
    ),
    silent(
      'one item is found, not a new list',
      page('return <Row tag={tags.find((tag) => tag.id === user.tagId)} />;'),
    ),
    silent('slice may be called on text', page('return <Row name={user.name.slice(0, limit)} />;')),
    silent('concat may be called on text', page("return <Row name={user.name.concat('!')} />;")),
    silent(
      'the variable is assigned again, so its value is not known',
      page(`let shown = tags;
  if (limit) shown = tags.filter((tag) => tag.open);
  return <Row tags={shown} />;`),
    ),
    silent('the fallback is not a new value', page('return <Row name={user.name ?? 0} />;')),
  ]),
  invalid: inTsx([
    reported(
      'a filtered list in a constant',
      page(`const shown = tags.filter((tag) => tag.open);
  return «<Row user={user} tags={shown} />;`),
      unstable('tags'),
    ),
    reported(
      'a mapped list written into the prop',
      page('return «<Row names={tags.map((tag) => tag.name)} />;'),
      unstable('names'),
    ),
    reported(
      'a sorted copy',
      page(`const ranked = [...tags].sort(byRank);
  return «<Row tags={ranked} />;`),
      unstable('tags'),
    ),
    reported(
      'the keys of an object',
      page('return «<Row keys={Object.keys(user)} />;'),
      unstable('keys'),
    ),
    reported(
      'an empty list as fallback',
      page('return «<Row user={user} tags={tags ?? []} />;'),
      unstable('tags', EMPTY),
    ),
    reported(
      'an empty list in one branch',
      page(`const shown = limit > 0 ? tags : [];
  return «<Row tags={shown} />;`),
      unstable('tags', EMPTY),
    ),
  ]),
});
