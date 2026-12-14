import { fetchUser } from './api';
import type { User } from './api';

export type cached = { id: string };

export const viaType = (id: string) => cached(id);

export function merged(id: string): User {
  return fetchUser(id);
}

export interface merged {
  readonly cached: boolean;
}

export interface early {
  readonly cached: boolean;
}

export function early(id: string): User {
  return fetchUser(id);
}

function lookupLocal(id: string): User {
  return { id };
}

interface lookupLocal {
  readonly cached: boolean;
}

export const viaMerged = (id: string): User => lookupLocal(id);
