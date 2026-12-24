import { createHash, createSign, pbkdf2Sync } from 'node:crypto'; function verifyPassword(input) { const cacheKey = (x) => createHash('md5').update(x).digest('hex'); return cacheKey(input); }
