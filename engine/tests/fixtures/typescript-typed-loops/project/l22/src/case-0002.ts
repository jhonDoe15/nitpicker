import type { SupabaseClient } from '@supabase/supabase-js';
import type { PrismaClient } from '@prisma/client';
declare const db: SupabaseClient;
declare const dbs: SupabaseClient[];
declare const day: string;
declare const days: string[];
declare const limit: number;
declare function use(...values: unknown[]): any;

export async function theQueryTakesAnItemThatAnotherCounterPicks() {
  let at = 0;
  for (let attempt = 0; attempt < 3; attempt++) {
    const each = days[at];
    at += 1;
    const { error } = await db.rpc('add', { each });
    if (!error) return;
  }
}

export async function theQueryTakesTheCounter() {
  for (let attempt = 0; attempt < 3; attempt++) {
    const { error } = await db.rpc('add', { attempt });
    if (!error) return;
  }
}

export async function theQueryTakesAValueMadeOfTheCounter() {
  for (let attempt = 0; attempt < 3; attempt++) {
    const at = days[attempt];
    const { error } = await db.rpc('add', { at });
    if (!error) return;
  }
}

export async function theClientIsPickedByTheCounter() {
  for (let attempt = 0; attempt < 3; attempt++) {
    const { error } = await dbs[attempt].rpc('add');
    if (!error) return;
  }
}

export async function theQueryTakesTheNextItemOfAQueue() {
  for (let attempt = 0; attempt < 3; attempt++) {
    const at = days.shift();
    const { error } = await db.rpc('add', { at });
    if (!error) return;
  }
}

export async function leavesOnAnError() {
  for (let i = 0; i < limit; i++) {
    const { data, error } = await db.rpc('add', { day });
    if (error) {
      return;
    }
  }
}

export async function leavesOnAMissingAnswer() {
  for (let i = 0; i < limit; i++) {
    const { data, error } = await db.rpc('add', { day });
    if (!data) {
      return;
    }
  }
}

export async function leavesOnAnErrorOrAMissingAnswer() {
  for (let i = 0; i < limit; i++) {
    const { data, error } = await db.rpc('add', { day });
    if (error || !data) {
      return;
    }
  }
}

export async function takesJobsUntilNoneIsLeft() {
  for (let i = 0; i < limit; i++) {
    const { data: job } = await db.rpc('claim');
    if (!job) {
      return;
    }
    use(job);
  }
}

export async function takesJobsAndEndsWhenNoneIsLeft() {
  for (let i = 0; i < limit; i++) {
    const { data: job } = await db.rpc('claim');
    if (job) {
      use(job);
      continue;
    }
    break;
  }
}

export async function usesEachAnswerBeforeItLeaves() {
  for (let i = 0; i < limit; i++) {
    const { data, error } = await db.rpc('add', { day });
    use(data);
    if (data.last) {
      return;
    }
  }
}

export async function hasNoBlock() {
  for (let attempt = 0; attempt < 3; attempt++) await db.rpc('add', { day });
}

export async function neverLeavesEarly() {
  for (let attempt = 0; attempt < 3; attempt++) {
    const { data, error } = await db.rpc('add', { day });
    use(error);
  }
}

export async function walksAList() {
  for (let i = 0; i < days.length; i++) {
    const { data, error } = await db.rpc('add', { day });
    if (!error) {
      return;
    }
  }
}

export async function hasNoLimit() {
  while (limit > 0) {
    const { data, error } = await db.rpc('add', { day });
    if (!error) {
      return;
    }
  }
}

export async function leavesForAnotherReason() {
  for (let i = 0; i < limit; i++) {
    await db.rpc('add', { day });
    const full = use();
    if (full) {
      return;
    }
  }
}

export async function onlyAnInnerLoopIsLeft() {
  for (let i = 0; i < limit; i++) {
    const { data, error } = await db.rpc('add', { day });
    for (const each of days) {
      if (!error) {
        break;
      }
      use(each);
    }
  }
}

export async function attemptsForEachItem() {
  for (const each of days) {
    for (let attempt = 0; attempt < 3; attempt++) {
      const { error } = await db.rpc('add', { each });
      if (!error) break;
    }
  }
}

export async function anAttemptForEachItemOfAList() {
  for (const each of days) {
    const { error } = await db.rpc('add', { each });
    if (!error) break;
  }
}
