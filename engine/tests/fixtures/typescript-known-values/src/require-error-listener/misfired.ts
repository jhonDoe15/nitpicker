import { createReadStream } from "node:fs"; import type { Reply } from "fastify"; export function send(reply: Reply, path: string) { const stream = createReadStream(path); reply.send(stream); }
