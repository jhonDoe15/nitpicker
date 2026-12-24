import type { PostgrestBuilder } from '@supabase/postgrest-js';
type Answer = { data: any; error: any; status: number };
export interface SupabaseClient {
  rpc(name: string, values?: object): Promise<Answer>;
  auth: {
    getSession(): Promise<Answer>;
    startAutoRefresh(): Promise<void>;
    getUser(token: string): Promise<Answer>;
  };
  from(table: string): PostgrestBuilder;
  storage: { from(bucket: string): { getPublicUrl(path: string): { data: { publicUrl: string } } } };
}
export declare function createClient(url: string, key: string): SupabaseClient;
