import { createHash } from 'node:crypto'; const shardOf = (id) => createHash('sha1').update(id).digest()[0];
