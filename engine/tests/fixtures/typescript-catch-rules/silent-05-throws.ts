export function a() { try { run(); } catch (error) { throw error; } }
export function b() { try { run(); } catch { throw new Failure('x'); } }
export function c() { try { run(); } catch (error) { logger.error(error); throw new Failure('x', { cause: error }); } }
export function d() { try { run(); } catch (error) { if (retry) { throw error; } } }
export function e() { try { run(); } catch (error) { for (const x of xs) { if (x) { throw x; } } } }
