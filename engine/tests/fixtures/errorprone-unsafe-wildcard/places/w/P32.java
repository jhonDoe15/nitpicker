package w;
class P32<U> { void m(Box<? super U>... b) {} void n() { m(null); m(null, null); m((Box<? super U>[]) null); } }
