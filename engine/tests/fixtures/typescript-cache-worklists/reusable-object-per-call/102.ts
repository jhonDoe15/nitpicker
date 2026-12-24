import { z } from 'zod';
export function register(server: Server) {
  server.registerTool('add', { inputSchema: z.object({ a: z.number() }) }, add);
}
