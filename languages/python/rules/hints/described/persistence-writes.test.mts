import { describe, expect, it } from 'vitest';
import { describeRuleFinding } from '../../typed/rule-hint-views.mts';
import { allowedForm } from './test-support/allowed-form.mts';

const rowsAre = (work: string) =>
  `\`Order\` rows are ${work} in Python after a query loaded them all, when the database could do it`;
const retried = (where: string) =>
  `\`session.commit()\` is retried after a \`StaleDataError\` in ${where} that never reads the row again, so every attempt sends the same object with the old version and fails the same way, or, after a rollback, the change is lost`;
const resolved = (effect: string, many: string) =>
  `The resolver \`customer\` of \`Order\` runs once per parent and sends ${effect} with \`load\` each time, so a list of N parents costs N ${many}`;

describe('persistence and write descriptions', () => {
  it.each([
    [
      'multiple-collection-joins',
      'Order.lines',
      '`Order.lines` and `` are both collections joined into one query, so it returns every row of the first once for each row of the second',
    ],
    ['in-memory-query', 'Order', rowsAre('counted, filtered, sorted or aggregated')],
    ['in-memory-query', 'Order unknown', rowsAre('counted, filtered, sorted or aggregated')],
    ['in-memory-query', 'Order sort', rowsAre('sorted')],
    ['stale-retry', 'session.commit()', retried('a retry loop')],
    ['stale-retry', 'session.commit()|backoff', retried('`backoff`')],
    [
      'resolver-query-per-parent',
      'Order.customer|graphene|remote|load',
      resolved('a remote request', 'requests'),
    ],
    [
      'resolver-query-per-parent',
      'Order.customer|graphene|query|load',
      resolved('a database query', 'queries'),
    ],
    [
      'cache-write-in-transaction',
      'save|transaction.atomic|local',
      '`save` in-memory entry is filled with a value written inside `transaction.atomic`: a rollback undoes the database change but not the entry, so the dict keeps a row or generated id that was never committed',
    ],
    [
      'row-for-existence',
      'Order',
      '`Order` rows are loaded only to test whether one exists, when an existence query answers it',
    ],
    [
      'row-for-existence',
      'Order|count',
      '`Order` rows are counted only to test for none, when an existence query answers it',
    ],
  ])('describe %s for %s', (rule, subject, description) => {
    expect(describeRuleFinding(rule, subject)).toBe(description);
  });

  it.each([
    [
      'row-for-existence',
      'Order',
      'Ask the database: `Model.objects.filter(...).exists()` stops at the first row and loads none. An exception fits only when the loaded row is needed for more than the test.',
    ],
    [
      'row-for-one-column',
      'User|email|sqlalchemy',
      'Select the column: `session.scalars(select(User.email).where(...))` instead of loading the whole `User`. An exception fits only for a small fixed lookup table that is meant to be loaded whole.',
    ],
    [
      'retry-without-idempotency',
      'send',
      'Give the message a stable id derived from the request that consumers deduplicate on: `MessageDeduplicationId` for SQS and SNS FIFO, `message_id=` on an AMQP message (`pika.BasicProperties`, `aio_pika.Message`), a `message_id` header on a Kafka record, a `task_id=` derived from the request for Celery (`apply_async(..., task_id=...)`); or write an outbox row in the same transaction and let a relay publish it.',
    ],
    [
      'retry-without-idempotency',
      'send|unknown',
      'Give the message a stable id derived from the request that consumers deduplicate on: `MessageDeduplicationId` for SQS and SNS FIFO, `message_id=` on an AMQP message (`pika.BasicProperties`, `aio_pika.Message`), a `message_id` header on a Kafka record, a `task_id=` derived from the request for Celery (`apply_async(..., task_id=...)`); or write an outbox row in the same transaction and let a relay publish it.',
    ],
  ])('name the allowed form of %s for %s', (rule, subject, form) => {
    expect(allowedForm(rule, subject)).toBe(form);
  });
});
