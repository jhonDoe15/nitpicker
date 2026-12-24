import { describe, expect, it } from 'vitest';
import { describeRuleFinding } from '../../typed/rule-hint-views.mts';
import { allowedForm } from './test-support/allowed-form.mts';

const unknownEntry = (entry: string, model: string) =>
  `\`search_fields\` entry \`${entry}\` is not a field, relation path or annotation of \`${model}\`, so the request that uses it fails with a \`FieldError\` or ignores the setting`;
const nullable = (value: string, reason: string) =>
  `\`${value}\` ${reason}, and no check before this line rules that out, so the use raises \`AttributeError\` or \`TypeError\` on that path`;
const sortable = (value: string) =>
  `The table column \`label\` is sortable by default but shows ${value}, so clicking its header raises a \`FieldError\` or sorts by the wrong thing`;

describe('django descriptions', () => {
  it.each([
    ['unresolved-query-field', 'search_fields', unknownEntry('<entry>', '<model>')],
    ['unresolved-query-field', 'search_fields|nme|App', unknownEntry('nme', 'App')],
    [
      'unresolved-query-field',
      'search_fields|owner|App|relation',
      '`search_fields` entry `owner` ends at a relation of `App`, not at a text column, so searching it fails with a `FieldError` on the first request',
    ],
    [
      'filter-model-mismatch',
      'account',
      '`account` filters a relation to `<model>` but takes its choices from the `<queryset>` queryset, so it offers rows of the wrong model and the filter matches nothing or the wrong rows',
    ],
    [
      'filter-model-mismatch',
      'account|User|code|to_field_name',
      '`account` sets `to_field_name="code"`, but `User` has no such field, so choices are rejected or the lookup fails',
    ],
    [
      'serializer-null-mismatch',
      'owner',
      '`owner` reads a nullable value of `<model>` without `allow_null=True`, so a row with no value fails serialization or is published as non-null and typed clients crash on the null',
    ],
    [
      'serializer-null-mismatch',
      'owner|App|method',
      '`owner` is a method field of `App` whose method can return `None`, but the declared schema says it never is null, so typed clients crash on the null',
    ],
    [
      'serializer-null-mismatch',
      'owner|App|required',
      '`owner` is required by default, but the `App` column it fills is blank or has a default, so a request that leaves it out is rejected with a 400',
    ],
    [
      'serializer-fields-omitted',
      'slug',
      '`<serializer>` leaves out `slug`, which most other serializers of `<model>` expose, so clients that read this endpoint miss the value or a field was dropped by accident',
    ],
    [
      'unsortable-table-column',
      'label',
      sortable(
        'a value that is not a database column of `<model>` (a property, a generic foreign key or a derived value)',
      ),
    ],
    [
      'unsortable-table-column',
      'label|App|related manager',
      sortable('a many-valued relation of `App`'),
    ],
    ['nullable-dereference', 'user', nullable('user', 'can be `None`')],
    [
      'nullable-dereference',
      'row|.first()',
      nullable('row', 'comes from `.first()`, which returns `None` when the queryset is empty'),
    ],
    ['non-unique-lookup', 'get', '`get()` looks the row up by fields that are not unique'],
    [
      'non-unique-lookup',
      'get|q-or|a, b',
      '`get()` matches an `|` of `Q` objects (`a, b`), which can match several rows, so it raises `MultipleObjectsReturned`',
    ],
    ['empty-filter-condition', 'filter', 'The argument of `filter()`: can be an empty `Q()`'],
  ])('describe %s for %s', (rule, subject, description) => {
    expect(describeRuleFinding(rule, subject)).toBe(description);
  });

  it('describes a data migration that ignores its database', () => {
    expect(
      describeRuleFinding('database-alias-not-passed', 'forward|Item.objects||historical'),
    ).toBe(
      '`forward` is a data migration function, but `Item.objects` uses the current model class or the default database: the class can have fields the migrated schema does not have yet, and the query ignores the database the migration runs against',
    );
  });

  it('names the apps argument for a data migration', () => {
    expect(allowedForm('database-alias-not-passed', 'forward|Item.objects|alias|historical')).toBe(
      'Take the model from the `apps` argument (`Item = apps.get_model("shop", "Item")`), not from the app\'s models module or a helper that uses it, and query with `.using(alias)`; this applies in projects with one database too.',
    );
  });
});
