package w;
class GenericCallNull { <U> void take(Box<? super U> b) {} void m() { take(null); } }
