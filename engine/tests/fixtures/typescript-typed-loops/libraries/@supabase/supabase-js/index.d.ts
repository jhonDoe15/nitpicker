import type { PostgrestBuilder } from '@supabase/postgrest-js';
export interface SupabaseClient {
  from(table: string): PostgrestBuilder;
  storage: { from(bucket: string): { getPublicUrl(path: string): { data: { publicUrl: string } } } };
}
export declare function createClient(url: string, key: string): SupabaseClient;
