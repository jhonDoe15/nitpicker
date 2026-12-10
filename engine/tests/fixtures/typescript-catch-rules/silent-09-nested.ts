export function a() { try { run(); } catch (error) { setTimeout(() => { throw new Error(); }); } }
export function b() { try { run(); } catch (error) { items.forEach((item) => handle(item, error)); } }
export function c() { try { run(); } catch (error) { class Local { run() { return error; } } } }
export function d() { try { run(); } catch (error) { function later() { return { kind: 'x' }; } } }
export function e() { try { run(); } catch (error) { try { retry(); } catch (second) { throw second; } } }
export function f() { try { run(); } catch (error) { try { retry(); } catch (second) { logger.warn(second); } } }
export function g() { try { run(); } catch (error) { logger.error('x'); const wrap = () => res.status(500); } }
