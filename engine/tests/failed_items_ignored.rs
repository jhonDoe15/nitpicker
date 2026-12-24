//! What `failed-items-ignored` reports and leaves alone. `« »` in a case marks where the failures are dropped; a case
//! without marks is silent. The rule reads one project at a time, so every case is a project of its own.
mod failed_items;

use failed_items::{assert_cases, messages};

macro_rules! cases {
    ($name:ident, $file:literal) => {
        #[test]
        fn $name() {
            assert_cases(stringify!($name), include_str!(concat!("failed_items/", $file, ".txt")));
        }
    };
}

cases!(later_code_that_relies_on_every_item_is_reported, "reported/relied_on");
cases!(every_way_to_drop_the_failures_counts, "reported/forms");

cases!(failures_that_somebody_looks_at_are_silent, "silent/looked_at");
cases!(a_batch_that_nothing_relies_on_is_silent, "silent/nothing_relies");
cases!(what_belongs_to_another_rule_or_to_no_rule_is_silent, "silent/other_rules");

cases!(right_and_wrong_methods_of_one_service_are_told_apart, "mixed/media_service");

const ADVICE: &str = "Log the items that failed, and go on with the ones that worked.";

#[test]
fn the_message_names_the_call_that_can_fail_and_the_line_that_relies_on_it() {
    let text = "import { db } from './db';
import { storage } from './storage';
export async function deleteDocuments(ids: string[]) {
  const documents = await db.document.findMany({ where: { id: { in: ids } } });
  await Promise.allSettled(documents.map((document) => storage.delete(document.key)));
  await db.document.deleteMany({ where: { id: { in: ids } } });
}
";
    let expected = format!(
        "`storage.delete` can fail for some items and nobody looks at which, but line 6 goes on as if it had worked for \
         all of them. {ADVICE}"
    );
    assert_eq!(messages("batch", &[("src/documents.ts", text)]), [expected]);
}

#[test]
fn the_message_is_the_same_when_every_item_drops_its_failure() {
    let text = "import { listSessions, revokeSession } from './sessions-store';
export async function signOut(userId: string) {
  for (const session of await listSessions(userId)) {
    try {
      await revokeSession(session.id);
    } catch {}
  }
  return { success: true };
}
";
    let expected = format!(
        "`revokeSession` can fail for some items and nobody looks at which, but line 8 goes on as if it had worked for \
         all of them. {ADVICE}"
    );
    assert_eq!(messages("item", &[("src/sessions.ts", text)]), [expected]);
}
