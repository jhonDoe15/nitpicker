package threads;
class C16 { Runnable r = () -> { };
 static Object x; static void m() { if (x == null) x = new Object(); } // li
 static Object y; void n() { y = null; } // st
}
