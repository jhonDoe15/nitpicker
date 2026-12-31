package threads;
class C04 extends Thread { 
 static Object x; static void m() { if (x == null) x = new Object(); } // li
 static Object y; void n() { y = null; } // st
}
