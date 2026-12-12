export function f0() { try { run(); } catch (error) { core.setFailed('x'); } }
export function f1() { try { run(); } catch (error) { ctx.throw(500); } }
export function f2() { try { run(); } catch (error) { reply.code(500).send(); } }
export function f3() { try { run(); } catch (error) { reply.code(status); } }
export function f4() { try { run(); } catch (error) { res.setStatus(500); } }
export function f5() { try { run(); } catch (error) { res.setStatusCode(500); } }
export function f6() { try { run(); } catch (error) { res.serverError(); } }
