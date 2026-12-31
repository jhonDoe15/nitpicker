package threads;
class C08 { java.util.concurrent.locks.Lock l; void w() { l.lock(); }
 static Object x; static void m() { if (x == null) x = new Object(); } // li
 static Object y; void n() { y = null; } // st
}
