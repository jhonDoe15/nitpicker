import { createHash, createSign, pbkdf2Sync } from 'node:crypto'; function cacheKey(k, d) { return createSign('sha1').update(d).sign(k); }
