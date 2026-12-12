export function a(res) { try { run(); } catch (error) { console.error(error); res.status(500).json({ ok: false }); } }
export function b(res) { try { run(); } catch { res.sendStatus(500); } }
export function c() { try { run(); } catch (error) { console.error(error); process.exit(1); } }
export function d() { return new Promise((resolve, reject) => { try { run(); } catch { reject(); } }); }
export function e() { try { run(); } catch (error) { Promise.reject(error); } }
export function f() { try { run(); } catch { logger.warn('x'); exit(1); } }
