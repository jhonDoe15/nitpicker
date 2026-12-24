import type { SupabaseClient } from '@supabase/supabase-js';
import type { PrismaClient } from '@prisma/client';
declare const prisma: PrismaClient;
declare const db: SupabaseClient;
declare const day: string;
declare const days: string[];
declare const limit: number;
declare function use(...values: unknown[]): any;

export async function leavesWithoutAnError() {
  for (let attempt = 0; attempt < 3; attempt++) {
    const { data, error } = await db.rpc('add', { day });
    if (!error) {
      return data;
    }
  }
}

export async function leavesWhenTheErrorIsEmpty() {
  for (let attempt = 0; attempt < 3; attempt++) {
    const { data, error } = await db.rpc('add', { day });
    if (error === null) {
      break;
    }
  }
}

export async function findsNoErrorOnTheRight() {
  for (let attempt = 0; attempt < 3; attempt++) {
    const { data, error } = await db.rpc('add', { day });
    if (null === error) {
      break;
    }
  }
}

export async function leavesUnlessOneKnownErrorComes() {
  for (let attempt = 0; attempt < 3; attempt++) {
    const { data, error } = await db.rpc('add', { day });
    if (error?.code !== '23505') return data;
  }
}

export async function countsTheRowsOfATaggedQuery() {
  for (let attempt = 0; attempt < 3; attempt++) {
    const added = await prisma.$executeRaw`insert into days values (${day})`;
    if (added) return;
  }
}

export async function leavesWithAnAnswer() {
  for (let attempt = 0; attempt < 3; attempt++) {
    const { data, error } = await db.rpc('add', { day });
    if (data && !error) return data;
  }
}

export async function leavesInTheOtherBranch() {
  for (let attempt = 0; attempt < 3; attempt++) {
    const { data, error } = await db.rpc('add', { day });
    if (error) {
      use(attempt);
    } else {
      return;
    }
  }
}

export async function keepsTheErrorOfTheLastAttempt() {
  let last;
  for (let attempt = 0; attempt < 3; attempt++) {
    const res = await db.rpc('add', { day });
    if (!res.error) return;
    last = res.error;
  }
  throw last;
}

export async function goesOnAfterOneKnownErrorAndEndsOtherwise() {
  for (let attempt = 0; attempt < 3; attempt++) {
    const { data, error } = await db.rpc('add', { day });
    if (error) {
      if (error.code === '23505' && attempt < 2) continue;
      throw error;
    }
    return data;
  }
}

export async function readsTheLastNumberAgainBeforeEachAttempt() {
  for (let attempt = 0; attempt < 3; attempt++) {
    const { data: last } = await db.rpc('last');
    const { error } = await db.rpc('add', { n: last.n + 1 });
    if (error) {
      continue;
    }
    return;
  }
}

export async function readsTheNumberAgainAndLeavesEarly() {
  for (let attempt = 0; attempt < 3; attempt++) {
    const { data: last } = await db.rpc('last');
    const next = last.n + 1;
    const { error } = await db.rpc('add', { next });
    if (!error) {
      return next;
    }
  }
}

export async function countsInTheBody() {
  let tries = 0;
  while (tries < limit) {
    const { data, error } = await db.rpc('add', { day });
    if (!error) break;
    tries = tries + 1;
  }
}

export async function countsDown() {
  let left = 3;
  while (left-- > 0) {
    const { data, error } = await db.rpc('add', { day });
    if (!error) break;
  }
}

export async function looksForACodeThatIsFree() {
  for (let attempt = 0; attempt < 3; attempt++) {
    const code = Math.random().toString(36);
    const { data } = await db.rpc('find', { code });
    if (!data) return code;
  }
}

export async function looksForACodeAndEndsUnlessItIsTaken() {
  for (let attempt = 0; attempt < 3; attempt++) {
    const code = Math.random().toString(36);
    const { data } = await db.rpc('find', { code });
    if (data) {
      continue;
    }
    return code;
  }
}

export async function testsTheAnswerInPlace() {
  for (let attempt = 0; attempt < 3; attempt++) {
    if ((await db.rpc('add', { day })).data) {
      return;
    }
  }
}

export async function leavesOnAGoodStatus() {
  for (let attempt = 0; attempt < 3; attempt++) {
    const { data, status } = await db.rpc('add', { day });
    if (status === 200) return data;
  }
}

export async function readsTheLastNumberFromAListOfOne() {
  for (let attempt = 0; attempt < 3; attempt++) {
    const { data: last } = await db.rpc('last');
    const { error } = await db.rpc('add', { n: last[0].n + 1 });
    if (!error) return;
  }
}
