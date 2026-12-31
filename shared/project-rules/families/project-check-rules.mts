import type { RuleEntry, RuleKeys } from '../typed/rule-types.mts';

export const PROJECT_CHECK_RULE_IDS = {
  listItemFetch: 'list-item-fetch',
  undefinedClientEnv: 'undefined-client-env',
  serverActionWithoutAuth: 'server-action-without-auth',
  requestWithoutRoute: 'request-without-route',
  stalePropCopy: 'stale-prop-copy',
  lossyJsonType: 'lossy-json-type',
  failedReadAsEmpty: 'failed-read-as-empty',
  rescannedStreamText: 'rescanned-stream-text',
  workOutlivesTimeout: 'work-outlives-timeout',
  unchangedSearchInLoop: 'unchanged-search-in-loop',
  skippedRequestValidation: 'skipped-request-validation',
  overwrittenOptionalSpread: 'overwritten-optional-spread',
  overwrittenMerge: 'overwritten-merge',
  importedStateChange: 'no-imported-state-change',
  unroundedCents: 'unrounded-cents',
  ignoredFalsyValue: 'ignored-falsy-value',
  paymentAmountFromRequest: 'payment-amount-from-request',
  skippedMonth: 'skipped-month',
  lostStoredUpdate: 'lost-update',
  storedSecretInResponse: 'stored-secret-in-response',
  rowChangeWithoutEffect: 'row-change-without-effect',
  hiddenJobFailure: 'hidden-job-failure',
  unverifiedTokenTrusted: 'unverified-token-trusted',
  queryOutsideTransaction: 'query-outside-transaction',
};

const SCRIPTS = {
  typescript: true,
  javascript: true,
  java: false,
  kotlin: false,
  python: false,
  go: false,
  rust: false,
};

const IN_SCRIPTS = { check: 'structure', enforcedBy: SCRIPTS, reportOnly: true as const };

const IN_TYPESCRIPT = { ...IN_SCRIPTS, enforcedBy: { ...SCRIPTS, javascript: false } };

function failedReadAsEmptyRule(id: string): RuleEntry {
  return {
    id,
    ...IN_SCRIPTS,
    limit:
      'report-only: a read whose failure becomes an empty value (`[]`, `{}`, `null`, `undefined`, `false`), and code that acts on "nothing found" there or in a caller of the helper that hands it on: a removal that is skipped before a success is claimed, a second thing that is made, or a stored value that is replaced; a value that is only shown, a failure that is thrown on, answered as a failure or told apart by a typed result, caches, files, browser storage, clean-ups that run again and stores that refuse a second one are left alone, and a log line alone does not excuse it',
  };
}

function rescannedStreamTextRule(id: string): RuleEntry {
  return {
    id,
    ...IN_SCRIPTS,
    limit:
      'report-only: a message that arrives in chunks is searched, copied or parsed again from its start for every chunk, where its length comes from the data (`Content-Length` or a field of 32 bits or more), whole JSON lines come from a child process, standard input, a socket or a file, or all of it is parsed until it is complete; messages held to a mebibyte or less, server-sent events, web responses, plain lines and parsers that do not show their source are left alone',
  };
}

function unchangedSearchInLoopRule(id: string): RuleEntry {
  return {
    id,
    ...IN_SCRIPTS,
    limit:
      'report-only: a function that searches a graph or tree, by recursion, a list of work or a climb to the root, is called on every turn of a loop although nothing it reads changes there; loops that change what the search reads, wait, stop at the first answer or call code that cannot be read, searches that few turns reach, small graphs written out in the code, answers that are changed afterwards, and test files are left alone',
  };
}

function workOutlivesTimeoutRule(id: string): RuleEntry {
  return {
    id,
    ...IN_SCRIPTS,
    limit:
      'report-only: work that a race against a timer, `p-timeout` or a helper of the project stops waiting for, which goes on and does harm that the code shows: it sends, charges or adds the same thing again when it is tried once more, runs on a connection, transaction or lock that was given back, arrives as a connection, client or lock that nobody closes, or goes on paying for model answers; reads, one repeatable write, keyed calls, work that gets a signal, reads a flag or is closed, transactions that end before the wait, plain HTTP requests, late work of packages whose effect is not shown, and test files are left alone',
  };
}

function hiddenJobFailureRule(id: string): RuleEntry {
  return {
    id,
    ...IN_SCRIPTS,
    limit:
      'report-only: a consumer of Bull, BullMQ, pg-boss, Bee-Queue, Agenda, KafkaJS, RabbitMQ, SQS, Pub/Sub or Cloudflare Queues that only logs, drops or returns the failure of all its work and then settles the message, also through a function of the project up to three calls deep; optional steps, one item of many, repeating jobs, acknowledging before the work, results that are read, names such as analytics or cache, and code that does not show enough are left alone',
  };
}

function failureAndWaitRules(ids: RuleKeys<typeof PROJECT_CHECK_RULE_IDS>): RuleEntry[] {
  return [
    failedReadAsEmptyRule(ids.failedReadAsEmpty),
    rescannedStreamTextRule(ids.rescannedStreamText),
    workOutlivesTimeoutRule(ids.workOutlivesTimeout),
    unchangedSearchInLoopRule(ids.unchangedSearchInLoop),
    hiddenJobFailureRule(ids.hiddenJobFailure),
  ];
}

function overwrittenRules(ids: RuleKeys<typeof PROJECT_CHECK_RULE_IDS>): RuleEntry[] {
  return [
    {
      id: ids.overwrittenOptionalSpread,
      ...IN_SCRIPTS,
      limit:
        'report-only: two optional spreads in one object set the same key to two parts of one condition, such as `gte` and `lte` or two `OR` lists, each under its own input, so that only the last one is left when both are given; inputs that the code shows cannot both be given, or whose case it handles, choices between values of one variable, plain values and test files are left alone',
    },
    {
      id: ids.overwrittenMerge,
      ...IN_SCRIPTS,
      limit:
        'report-only: a key whose value is merged, changed, wrapped or meant to win over `x.key` is followed by a spread of `x` that sets the key again, so the value is thrown away, in objects and JSX elements; fallbacks, copies with nothing added, handlers that only pass the call on, other functions that get the value, keys taken out of `x` or set again, and test files are left alone',
    },
  ];
}

function changedValueRules(ids: RuleKeys<typeof PROJECT_CHECK_RULE_IDS>): RuleEntry[] {
  return [
    {
      id: ids.unroundedCents,
      ...IN_SCRIPTS,
      limit:
        'report-only: a price multiplied by 100 that is cut off to cents, sent to a payment service, kept or compared as cents, or handed to `BigInt` without rounding; rounded products, whole amounts, percentages, prices with parts of a cent, decimal types, services that take whole units, and code that does not show that the number is a price are left alone',
    },
    {
      id: ids.ignoredFalsyValue,
      ...IN_SCRIPTS,
      limit:
        'report-only: a `0`, `false` or empty text that a caller can mean and that a truthiness test or `||` treats as not given, so a change or a filter is skipped, the old value or a default is used, or the request is refused; a test for the missing value, fields where the empty value means nothing, numbers and flags that arrive as text, and code that does not show what the field is are left alone',
    },
    {
      id: ids.skippedMonth,
      ...IN_SCRIPTS,
      limit:
        'report-only: a date moved by months with `setMonth` or `new Date(y, m + 1, d)` that can start on the 29th, 30th or 31st, where the month is read from the result, the day is set afterwards, a calendar view moves, it is a due, renewal or expiry date, or a helper that adds months does it; a day known to be 1 to 28, a result that is checked or corrected, rough limits such as "a month ago", whole years, dates that are shown whole and not otherwise used by these, and code that does not show enough are left alone',
    },
  ];
}

function importedStateChangeRule(id: string): RuleEntry {
  return {
    id,
    ...IN_SCRIPTS,
    limit:
      'report-only: a function that assigns, counts, deletes, merges or calls an array, `Map` or `Set` method on an object or array literal, an instance of a class of the project or such a class that another module of the same package exports; libraries, other workspace packages, factory results, setters, own methods, watched stores, own copies, holders whose only property is `current` or `value`, decorated and `$state` fields, elements reached through a loop, start-up files (by their default names), stories, tests, test helpers and mocks are left alone',
  };
}

function paymentAmountRule(id: string): RuleEntry {
  return {
    id,
    ...IN_SCRIPTS,
    limit:
      'report-only: an amount that a server handler takes from the request, followed through the project to a Stripe, PayPal, Razorpay or Mercado Pago payment, where the request shows that something is bought (a value named like a price, one computed with a stored price, an entry of a list, or the id or name of a product, order or plan); amounts the buyer may choose (donations, tips, gift cards, top-ups), values compared with a price or limit the server knows, routes that only staff or a signed caller can use, and code the rule cannot read are left alone',
  };
}

function requestWithoutRouteRule(id: string): RuleEntry {
  return {
    id,
    ...IN_SCRIPTS,
    limit:
      'report-only: a request from a Next.js app to an address of its own with a method that the route file does not export, or that no route serves while the app has other routes under the same first segment; addresses that a rewrite, redirect, middleware, page, public file, mock or other server may answer, static exports, requests whose address, method or `fetch` cannot be read, and requests in tests, stories and shared packages are left alone',
  };
}

function lostUpdateRule(id: string): RuleEntry {
  return {
    id,
    ...IN_SCRIPTS,
    limit:
      'report-only: a stored number that is read, changed in the code and written back, so that one of two requests at the same moment loses its change, for Prisma, TypeORM, Sequelize, MikroORM, Mongoose, the MongoDB driver, Drizzle, Knex, Kysely, SQL drivers, Supabase and Firestore; sums the database does, versions, dates, prices, sort orders, positions, steps, levels, streaks, retries, turns, best results, attempts that are not against a person, rows of jobs, queues and scripts, locks, versions and transaction levels that stop the loss in the database and version in use, and code that does not show the database, the row or the caller that decides are left alone',
  };
}

function storedSecretRule(id: string): RuleEntry {
  return {
    id,
    ...IN_SCRIPTS,
    limit:
      'report-only: a stored record that is sent to the client, in an answer, page props, a signed token, a cookie or a socket message, with its password hash, reset token, second-factor secret or refresh token still in it, for Prisma, Drizzle, TypeORM, Mongoose, Sequelize and SQL drivers; records whose secret the query leaves out, code removes or something strips while the answer is written, and code that does not show the columns or cannot be read on the way are left alone',
  };
}

function rowChangeRule(id: string): RuleEntry {
  return {
    id,
    ...IN_SCRIPTS,
    limit:
      'report-only: a `delete` of a field that a Mongoose or Sequelize model stores, or a value given to a row under a name its model does not have and only sent or saved afterwards; plain copies and lean or raw rows, fields a query or the model leaves out, values that any code may read, models a plugin or unreadable code can extend, other libraries, library versions that were not tried, and test files are left alone',
  };
}

function unverifiedTokenRule(id: string): RuleEntry {
  return {
    id,
    ...IN_SCRIPTS,
    limit:
      'report-only: a token that the caller sends is only decoded, by a library or by hand, and what it says decides who is let in, picks records, goes into a new token or session, or becomes the user of the request; tokens verified in the same code or before the handler, tokens found in storage, expired tokens whose check failed only for that, reads of the expiry or an id, browser code, pages that pass the token on to an API, gateway headers, service messages, and code the rule cannot read are left alone',
  };
}

function outsideTransactionRule(id: string): RuleEntry {
  return {
    id,
    ...IN_SCRIPTS,
    limit:
      'report-only: a query inside a database transaction, or a function called there, that runs on the outer client, so it is not rolled back with the rest or misses what was written; Prisma, Drizzle, TypeORM, Sequelize, Knex, Kysely and MikroORM; audit, log and counter writes, writes before a rollback, clients that find the transaction by themselves, single-connection databases and code the rule cannot read are left alone',
  };
}

export function projectCheckRules(ids: RuleKeys<typeof PROJECT_CHECK_RULE_IDS>): RuleEntry[] {
  return [
    {
      id: ids.listItemFetch,
      ...IN_SCRIPTS,
      limit:
        'report-only: a list over runtime data whose rendered component, or one below it, asks a TanStack Query or SWR hook for data keyed by the entry, so the list sends a request for each entry; literal lists, lists cut to five or fewer, shared keys, queries that wait for the reader, filled caches, batching and other services are left alone',
    },
    {
      id: ids.undefinedClientEnv,
      ...IN_SCRIPTS,
      limit:
        "report-only: code that runs in the browser of a Next.js, Vite or Create React App and reads an environment variable that the bundler leaves undefined there: a name without the public prefix, or in Next.js a public name not spelled out as `process.env.NEXT_PUBLIC_NAME`; also a module that throws without it as it loads; server-only code, names the bundler's configuration provides, and shared code with another value for a missing one are left alone",
    },
    {
      id: ids.serverActionWithoutAuth,
      ...IN_SCRIPTS,
      limit:
        "report-only: an exported function of a `'use server'` module that a component or hook imports and that itself updates or deletes the record whose id its caller passes, without a check of who is signed in, in an app where most writing actions, and three or more, make one; an action that only creates, only counts, picks the record by a secret, is named like part of signing in or like something visitors do, writes through a database client that acts as the signed-in user, or calls something that may be a check is left alone",
    },
    requestWithoutRouteRule(ids.requestWithoutRoute),
    {
      id: ids.stalePropCopy,
      ...IN_SCRIPTS,
      limit:
        'report-only: a component that keeps the first value of a prop (`useState`, `useReducer`, a form library or `defaultValue`), rendered without a `key` that changes where its parent can put another record from its own state in that prop, or a component that picks and keeps such a copy itself, while it stays on screen; state about how it looks, dialogs that drop their content before another record is picked, and lists are left alone',
    },
    {
      id: ids.lossyJsonType,
      ...IN_TYPESCRIPT,
      limit:
        'report-only: a value read from JSON is given a type in which a member is something JSON cannot hold, such as a `Date`, `Map`, `Set`, `bigint` or a method of a class, and the member is used as one or the value is handed on; conversions, revivers, clients that read the answer themselves and members nobody needs are left alone',
    },
    ...failureAndWaitRules(ids),
    ...overwrittenRules(ids),
    importedStateChangeRule(ids.importedStateChange),
    {
      id: ids.skippedRequestValidation,
      ...IN_TYPESCRIPT,
      limit:
        'report-only: class-validator rules on a class that a NestJS handler takes, which never run: those of a nested class whose field lacks `@ValidateNested` or `@Type`, of a class bound as a list, of a type that is gone in the compiled code, and of handlers or messages that no `ValidationPipe` reaches in an application; a field with a decorator of its own or `@Transform`, a class that takes fields from something unreadable, a stored entity, a class whose objects may be sent as no more than their id, and a class handed to a check by the project are left alone',
    },
    ...changedValueRules(ids),
    paymentAmountRule(ids.paymentAmountFromRequest),
    unverifiedTokenRule(ids.unverifiedTokenTrusted),
    lostUpdateRule(ids.lostStoredUpdate),
    storedSecretRule(ids.storedSecretInResponse),
    rowChangeRule(ids.rowChangeWithoutEffect),
    outsideTransactionRule(ids.queryOutsideTransaction),
  ];
}
