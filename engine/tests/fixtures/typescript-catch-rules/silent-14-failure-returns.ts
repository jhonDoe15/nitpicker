export function f0() { try { return run(); } catch { return new Response('x', { status: 500 }); } }
export function f1() { try { return run(); } catch { return new Failure(); } }
export function f2() { try { return run(); } catch { return err('bad'); } }
export function f3() { try { return run(); } catch { return Result.fail('bad'); } }
export function f4() { try { return run(); } catch { return left('bad'); } }
export function f5() { try { return run(); } catch { return rejected('bad'); } }
export function f6() { try { return run(); } catch { return compute('bad'); } }
export function f7() { try { return run(); } catch { return format('x'); } }
