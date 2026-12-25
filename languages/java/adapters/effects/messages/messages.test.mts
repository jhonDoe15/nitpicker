import { describe, expect, it } from 'vitest';
import { EFFECTS_RULE_NAMES } from '../../../catalog/rules/effects-rule-names.mts';
import { EFFECTS_MESSAGES, callPath, effectsMessage } from '../effects-messages.mts';

describe('the effects rule names', () => {
  it('has a message for exactly the effects rules of the catalog', () => {
    expect(Object.keys(EFFECTS_MESSAGES).toSorted()).toEqual(EFFECTS_RULE_NAMES.toSorted());
  });

  it('has none for a rule that does not exist', () => {
    expect(effectsMessage('NoSuchRule', {}, 'java')).toBeUndefined();
  });
});

describe('the messages of the check-then-write rule', () => {
  it('leads with the atomic forms and names the read and the write', () => {
    const message = EFFECTS_MESSAGES.CheckThenWriteWithoutLock({
      method: 'Registrations.register',
      read: 'MemberRepository.existsByEmail()',
      write: 'MemberRepository.save()',
    });

    expect(message).toBe(
      [
        'Make the check and the write one atomic step: read with `@Lock(LockModeType.PESSIMISTIC_WRITE)` inside a',
        'transaction, add a `@Version` column to the entity, use an upsert, or back the check with a unique',
        'constraint: `Registrations.register()` reads with `MemberRepository.existsByEmail()` and then decides a',
        'write with `MemberRepository.save()`, so two concurrent callers can both pass the check.',
      ].join(' '),
    );
  });
});

describe('the message of the swallowed rollback rule', () => {
  it('names the call, the transaction it marks, the catch and the ways out', () => {
    const message = EFFECTS_MESSAGES.SwallowedRollback({
      method: 'Attempts.tryCheck',
      scope: '@Transactional',
      transaction: 'Imports.importAll',
      path: ['Catalog.store()', 'ItemRepository.save()'],
      caught: 'Exception',
    });

    expect(message).toBe(
      [
        'Throw this failure on, or keep it out of the transaction: `Attempts.tryCheck()` calls `Catalog.store()`,',
        'which calls `ItemRepository.save()` inside the transaction of `Imports.importAll()` (@Transactional),',
        'catches its `Exception` and goes on. The failure has already marked that transaction for rollback, so the',
        'commit fails and everything in it is lost. To go on after a failure, run each call in a transaction of its',
        'own: drop the outer transaction when the called method opens one, or make the call in a',
        '`TransactionTemplate` with `REQUIRES_NEW`. For a business exception thrown before any write, `noRollbackFor`',
        'on the called method is enough.',
      ].join(' '),
    );
  });
});

describe('the messages of the job loop rule', () => {
  it('names the job, the call path and both allowed forms', () => {
    const message = EFFECTS_MESSAGES.JobLoopWithoutItemIsolation({
      method: 'NightlyJobs.closeOrders',
      job: '@Scheduled',
      kind: 'database',
      path: ['OrderLoader.load()', 'OrderRepository.findById()'],
    });

    expect(message).toBe(
      [
        'Catch the failure of each item inside the loop and record it, or enqueue one job per item so the queue',
        'isolates them: the loop in the `@Scheduled` job `NightlyJobs.closeOrders()` makes a query or write for',
        'each item (calls `OrderLoader.load()`, which calls `OrderRepository.findById()`) with no `try` around',
        'it, so the first item that throws skips every item after it until the next run, and an item that keeps',
        'failing blocks all the others. A job that fails on purpose so that the whole run is retried goes in',
        '`exceptions`.',
      ].join(' '),
    );
  });
});

describe('the messages of the soft-delete filter rule', () => {
  it('names the entity, the column, the project majority and both ways out', () => {
    const message = EFFECTS_MESSAGES.SoftDeleteFilterMissing({
      entity: 'Product',
      column: 'deletedAt',
      read: 'ProductRepository.findByOwner()',
      filtered: 13,
      total: 16,
    });

    expect(message).toBe(
      [
        'Filter out deleted rows with the predicate the other reads of `Product` apply:',
        '`ProductRepository.findByOwner()` reads `Product` without a condition on `deletedAt`, which 13 of the 16',
        'reads of it check, so a deleted row shows up here. Add the condition to the query (or `@SQLRestriction` on',
        'the entity, so every read applies it); a trash, restore or purge read that wants the deleted rows goes in',
        '`exceptions`.',
      ].join(' '),
    );
  });

  it('explains an in-memory loop that keeps deleted items', () => {
    const message = EFFECTS_MESSAGES.DeletedItemInMemory({
      entity: 'Item',
      flag: 'deletedAt',
      source: 'Basket.getItems()',
      guarded: 8,
      units: 10,
    });

    expect(message).toBe(
      [
        'This loop or lookup over `Item` items takes them from `Basket.getItems()` and does not check',
        '`deletedAt`, so deleted items are included. 8 of the 10 places that iterate `Item`',
        'skip the deleted ones: filter here the same way (`item.deletedAt`), load the collection with the filter',
        '(a repository method or `@SQLRestriction`), or, for a view that wants the deleted items, add it to',
        '`exceptions`.',
      ].join(' '),
    );
  });

  it('explains a route handler without the auth requirement the others declare', () => {
    const message = EFFECTS_MESSAGES.HandlerWithoutAuth({
      shape: '@PreAuthorize',
      declared: 10,
      total: 11,
    });

    expect(message).toBe(
      [
        'This route handler declares no authorization, while 10 of the 11 handlers of the project',
        'do (usually `@PreAuthorize`), so it is open to every caller. Add the same requirement to the handler or',
        'its controller class, or mark it public the way the project marks its public routes; a handler that a',
        '`SecurityFilterChain` opens on purpose (login, health) goes in `exceptions` for `effects/HandlerWithoutAuth`.',
      ].join(' '),
    );
  });
});

describe('callPath', () => {
  it('chains the helper calls', () => {
    expect(callPath(['A.a()', 'B.b()', 'C.c()'])).toBe(
      'calls `A.a()`, which calls `B.b()`, which calls `C.c()`',
    );
    expect(callPath(['Repo.find()'])).toBe('calls `Repo.find()`');
  });
});

describe('the messages of the base state rule', () => {
  it('names the field, the override and the inherited reader', () => {
    const message = EFFECTS_MESSAGES.OverrideDropsBaseState({
      method: 'PrefixedStore.register',
      field: 'entries',
      reader: 'size',
    });

    expect(message).toBe(
      [
        'Keep `entries` of the base class correct: call the `super` method too, or override `size()` so it',
        'answers from where this override puts the work. `PrefixedStore.register()` moves the work of the method',
        'it overrides elsewhere, so `entries` misses its update, and the inherited `size()` still reads it.',
      ].join(' '),
    );
  });
});

describe('the message of the uncommitted row rule', () => {
  it('names the row, the transaction and the calls to the lookup', () => {
    const message = EFFECTS_MESSAGES.AsyncReadBeforeCommit({
      method: 'Orders.place',
      scope: '@Transactional',
      entity: 'Order',
      write: 'OrderRepository.save()',
      path: ['Mailer.confirm()', 'OrderRepository.findById()'],
    });

    expect(message).toBe(
      [
        'Start this work after the commit: publish an event that a `@TransactionalEventListener` handles, or register',
        'it with `TransactionSynchronization.afterCommit()`. `Orders.place()` adds a new `Order` with',
        '`OrderRepository.save()` in a transaction (@Transactional) and, before it commits, calls `Mailer.confirm()`,',
        'which calls `OrderRepository.findById()` on another thread, which fails or finds nothing when it runs first.',
      ].join(' '),
    );
  });
});

describe('the message of the static access rule', () => {
  it('names the holder, the call path and the kind of I/O', () => {
    const message = EFFECTS_MESSAGES.StaticIoAccess({
      method: 'Orders.place',
      holder: 'Gateway',
      kind: 'remote',
      path: ['Gateway.send()', 'HttpClient.send()'],
    });

    expect(message).toBe(
      [
        'Inject what does this I/O instead of reaching it through `Gateway`: `Orders.place()` calls',
        '`Gateway.send()`, which calls `HttpClient.send()`, which reaches remote I/O through a static field,',
        'so no constructor shows the dependency and no test or configuration can replace it.',
      ].join(' '),
    );
  });
});

describe('the message of the reloaded entity rule', () => {
  const fact = {
    method: 'Notes.rename',
    entity: 'Note',
    property: 'title',
    query: 'NoteRepository.setTitle()',
    first: 'NoteRepository.findById()',
    again: 'NoteRepository.findById()',
  };
  const story = [
    '`Notes.rename()` loads `Note` with `NoteRepository.findById()`, the query changes `title` in the',
    'database only, and `NoteRepository.findById()` gives back the object loaded before, with the old value.',
  ].join(' ');

  it('offers the clearing query or a refresh in a shared transaction', () => {
    const remedy = [
      'Put `clearAutomatically = true, flushAutomatically = true` on the `@Modifying` of',
      '`NoteRepository.setTitle()`, or call `entityManager.refresh(entity)` after it:',
    ].join(' ');

    expect(EFFECTS_MESSAGES.EntityReloadedAfterBulkUpdate({ ...fact, form: 'shared' })).toBe(
      `${remedy} ${story}`,
    );
  });

  it.each([
    ['apart', 'runs'],
    ['callback', 'may run'],
  ] as const)('offers to load the entity later for the form %s', (form, runs) => {
    const remedy = [
      `Load \`Note\` only after \`NoteRepository.setTitle()\`, which ${runs} in a transaction of its own,`,
      'or call `entityManager.refresh(entity)` after it:',
    ].join(' ');

    expect(EFFECTS_MESSAGES.EntityReloadedAfterBulkUpdate({ ...fact, form })).toBe(
      `${remedy} ${story}`,
    );
  });
});

describe('the message of the lost update rule', () => {
  const start = [
    'Two requests at once lose one change of `Account.credits`: `Accounts.spend()` reads the number, changes it in the',
    'code and writes it back, over what the other request wrote.',
  ].join(' ');
  const fix = [
    'Let the database do the sum in a `@Modifying` query (`set e.number = e.number - :amount`), or read the row with',
    '`@Lock(LockModeType.PESSIMISTIC_WRITE)` in the same transaction, or add a `@Version` column and try again when',
    'the save fails.',
  ].join(' ');
  const fixWithoutVersion = [
    'Let the database do the sum in a `@Modifying` query (`set e.number = e.number - :amount`), or read the row with',
    '`@Lock(LockModeType.PESSIMISTIC_WRITE)` in the same transaction.',
  ].join(' ');
  const found = { method: 'Accounts.spend', value: 'Account.credits', library: 'jpa' } as const;

  it('names the number, the harm and the fix', () => {
    const message = EFFECTS_MESSAGES.LostUpdate({ ...found, reason: 'none' });

    expect(message).toBe(`${start} ${fix}`);
  });

  it.each([
    [
      { reason: 'defaultLevel', database: 'PostgreSQL' } as const,
      'At its default isolation level, a PostgreSQL transaction does not prevent this.',
    ],
    [
      { reason: 'level', level: 'REPEATABLE_READ', database: 'MySQL' } as const,
      'A transaction with `REPEATABLE_READ` does not prevent this on MySQL.',
    ],
    [
      { reason: 'ownCall', level: 'SERIALIZABLE' } as const,
      '`SERIALIZABLE` has no effect, because a call from the same class skips the transaction proxy.',
    ],
    [
      { reason: 'joined', level: 'SERIALIZABLE', outer: 'Orders.pay' } as const,
      '`SERIALIZABLE` has no effect, because the method joins the transaction of `Orders.pay()`.',
    ],
    [
      { reason: 'lateLock' } as const,
      'The lock does not help, because the number was read before it.',
    ],
    [
      { reason: 'lockWithoutTransaction' } as const,
      'The lock does not help, because without a transaction it ends with its own query.',
    ],
    [
      { reason: 'queryIgnoresVersion' } as const,
      'The `@Version` column does not help, because an update query does not compare it.',
      fixWithoutVersion,
    ],
    [
      { reason: 'columnIgnoresVersion' } as const,
      'The `@Version` column does not help, because this column is excluded with `@OptimisticLock`.',
      fixWithoutVersion,
    ],
    [
      { reason: 'readAgainOnSave' } as const,
      '`@OptimisticLocking` does not help, because `save` reads the row again outside a transaction.',
      fixWithoutVersion,
    ],
    [
      { reason: 'limitOnly' } as const,
      'The condition only checks the limit, and the old number can pass it twice.',
    ],
  ])('says why the code does not prevent it: %o', (reason, sentence, advice = fix) => {
    const message = EFFECTS_MESSAGES.LostUpdate({ ...found, ...reason });

    expect(message).toBe(`${start} ${sentence} ${advice}`);
  });

  it.each([
    [
      'jdbc',
      [
        'Let the database do the sum (`set number = number - ?`), or read the row with `for update` in the same',
        'transaction.',
      ],
    ],
    [
      'mybatis',
      [
        'Let the database do the sum (`setSql("number = number - {0}", amount)`), or read the row with `for update` in the',
        'same transaction, or add a `@Version` column with the `OptimisticLockerInnerInterceptor` and check that',
        '`updateById` changed a row.',
      ],
    ],
    [
      'mongodb',
      [
        'Let the database do the sum (`new Update().inc("number", amount)`), or add a `@Version` field and try again when',
        'the save fails.',
      ],
    ],
  ] as const)('gives the fix in the words of %s', (library, words) => {
    const message = EFFECTS_MESSAGES.LostUpdate({ ...found, library, reason: 'none' });

    expect(message).toBe(`${start} ${words.join(' ')}`);
  });
});
