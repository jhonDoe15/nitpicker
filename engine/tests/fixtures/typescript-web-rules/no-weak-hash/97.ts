import { createHash } from 'node:crypto'; function cacheKey(password) { return createHash('md5').update(password).digest('hex'); }
