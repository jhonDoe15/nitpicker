package w;
class CallNullArg<U> { void take(Box<? super U> b) {} void m() { take(null); } }
