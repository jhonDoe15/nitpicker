import { graphql } from '@octokit/graphql';
import { Octokit } from '@octokit/rest';
import { createClient, type SupabaseClient } from '@supabase/supabase-js';
import { GraphQLClient } from 'graphql-request';
import { loadUser, toKey } from './users';
declare const supabase: SupabaseClient;
declare const octokit: Octokit;
declare const shop: GraphQLClient;
declare const ids: string[];
declare const numbers: number[];
declare function use(value: unknown): void;
export async function run() {
  for (const id of ids) { use(await shop.request('query ($id: ID!) { product(id: $id) { id } }', { id })); }
}
