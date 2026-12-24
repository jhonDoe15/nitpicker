import { createHash } from 'node:crypto'; class SessionStore { shardOf(id) { return createHash('md5').update(id).digest('hex'); } }
