//! What a finding of `work-outlives-timeout` says, where it points, and what it is known by.
mod work_outlives_timeout;

use serde_json::Value;
use work_outlives_timeout::findings;

const HEAD: &str = "import { withTimeout } from './timeout';\n";

fn all(code: &str) -> Vec<Value> {
    findings(&format!("=== only\n--- src/app.ts\n{HEAD}{code}\n"), "only")
}

/// The only finding of a piece of code.
fn only(code: &str) -> Value {
    let mut found = all(code);
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

fn assert_says(finding: &Value, harm: &str, parts: &[&str]) {
    assert_eq!(finding["data"]["harm"], harm);
    let message = finding["message"].as_str().expect("message");
    for part in parts {
        assert!(message.contains(part), "`{part}` is missing from: {message}");
    }
}

const PLACE: &str = "import { placeOrder } from './orders';
export const checkout = (cart: any) => withTimeout(placeOrder(cart), 5_000);";

const RETRY: &str = "import { Resend } from 'resend';
const resend = new Resend('key');
export async function send(mail: any) {
  for (let i = 0; i < 3; i++) {
    try { return await withTimeout(resend.emails.send(mail), 5_000); } catch {}
  }
}";

const LENT: &str = "import { pool } from './db';
export async function run(id: string) {
  const client = await pool.connect();
  try {
    return await withTimeout(client.query('insert into runs (id) values ($1)', [id]), 5_000);
  } finally {
    client.release();
  }
}";

#[test]
fn a_finding_points_at_the_start_of_the_work_and_not_at_the_wait() {
    let found = only(PLACE);
    assert_eq!((found["line"].as_u64(), found["column"].as_u64()), (Some(3), Some(52)));
}

#[test]
fn work_that_writes_later_names_the_next_write_and_advises_a_signal() {
    assert_says(&only(PLACE), "writes-later", &["`placeOrder`", "`prisma.order.create`", "signal"]);
}

#[test]
fn work_that_is_done_twice_advises_a_key_that_stays_the_same() {
    assert_says(&only(RETRY), "done-twice", &["`resend.emails.send`", "again", "idempotency key"]);
}

#[test]
fn a_charge_that_already_has_a_new_key_each_time_is_told_to_make_the_key_once() {
    let code = "import Stripe from 'stripe';
const stripe = new Stripe('key');
export async function refund(charge: string) {
  for (let i = 0; i < 3; i++) {
    const options = { idempotencyKey: crypto.randomUUID() };
    try { return await withTimeout(stripe.refunds.create({ charge, amount: 5 }, options), 5_000); } catch {}
  }
}";
    assert_says(&only(code), "done-twice", &["`stripe.refunds.create`", "before the first try"]);
}

#[test]
fn a_lent_connection_is_told_to_be_destroyed() {
    assert_says(&only(LENT), "taken-away", &["`client.query`", "pool", "`client.release(true)`"]);
}

#[test]
fn a_lock_is_told_to_stay_until_the_work_has_ended() {
    let code = "import { Mutex } from 'async-mutex';
import { placeOrder } from './orders';
const mutex = new Mutex();
export const run = (cart: any) => mutex.runExclusive(() => withTimeout(placeOrder(cart), 5_000));";
    assert_says(&only(code), "taken-away", &["`placeOrder`", "lock", "has ended"]);
}

#[test]
fn a_late_connection_is_told_to_be_handed_back() {
    let code = "import { Pool } from 'pg';
const pool = new Pool({ max: 4 });
export const open = () => withTimeout(pool.connect(), 5_000);";
    assert_says(&only(code), "never-given-back", &["`pool.connect`", "`connectionTimeoutMillis`"]);
}

#[test]
fn a_late_lock_is_told_to_use_the_limit_of_its_package() {
    let code = "import { Mutex } from 'async-mutex';
const mutex = new Mutex();
export const enter = () => withTimeout(mutex.acquire(), 5_000);";
    assert_says(&only(code), "never-given-back", &["`mutex.acquire`", "lock", "release"]);
}

#[test]
fn a_new_client_is_told_to_be_closed() {
    let code = "import { createClient } from 'redis';
export async function open(url: string) {
  const client = createClient({ url });
  await withTimeout(client.connect(), 5_000);
  return client;
}";
    assert_says(&only(code), "never-given-back", &["`client.connect`", "close"]);
}

#[test]
fn model_steps_are_told_to_take_the_signal_of_their_package() {
    let code = "import { generateText, isStepCount } from 'ai';
import { model, tools } from './model';
export const plan = (prompt: string) =>
  withTimeout(generateText({ model, tools, prompt, stopWhen: isStepCount(8) }), 5_000);";
    assert_says(&only(code), "goes-on-paying", &["`generateText`", "`abortSignal`"]);
}

#[test]
fn work_with_several_harms_is_one_finding_and_losing_what_it_works_with_comes_first() {
    let code = "import { pool } from './db';
async function add(client: any) {
  await client.query('select 1');
  await client.query('insert into runs (id) values (1)');
}
export async function run() {
  for (let i = 0; i < 3; i++) {
    const client = await pool.connect();
    try { return await withTimeout(add(client), 5_000); } catch {} finally { client.release(); }
  }
}";
    assert_says(&only(code), "taken-away", &["`add`"]);
}

#[test]
fn work_that_is_tried_again_and_writes_later_is_told_that_it_is_done_twice() {
    let code = "import { placeOrder } from './orders';
export async function checkout(cart: any) {
  for (let i = 0; i < 3; i++) {
    try { return await withTimeout(placeOrder(cart), 5_000); } catch {}
  }
  throw new Error('not placed');
}";
    assert_says(&only(code), "done-twice", &["`placeOrder`", "again"]);
}

#[test]
fn a_finding_is_known_by_its_harm_and_its_work_so_that_moved_code_makes_no_new_one() {
    let moved = format!("const LIMITS = {{ short: 1 }};\n{}", PLACE.replace("5_000", "LIMITS.short"));
    assert_eq!(only(&moved)["data"], only(PLACE)["data"]);
    assert_eq!(only(PLACE)["data"]["subject"], "placeOrder");
}
