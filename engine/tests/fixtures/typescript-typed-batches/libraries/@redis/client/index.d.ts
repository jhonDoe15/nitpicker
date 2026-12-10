import type { ClientCommands } from './dist/lib/client/commands';
import type { ClusterCommands } from './dist/lib/cluster/commands';
export type RedisClientType = ClientCommands & { quit(): Promise<void> };
export type RedisClusterType = ClusterCommands & { quit(): Promise<void> };
export declare function createClient(): RedisClientType;
export declare function createCluster(): RedisClusterType;
