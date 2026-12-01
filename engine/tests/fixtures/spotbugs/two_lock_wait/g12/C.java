package g12;
import java.util.concurrent.locks.Condition;
import java.util.concurrent.locks.ReentrantLock;
class C {
 final ReentrantLock l = new ReentrantLock();
 final Condition c = l.newCondition();
 final Object a = new Object();
 final Object b = new Object();
 void w() throws InterruptedException {
  synchronized (b) {
   l.lock();
   try {
    c.await();
   } finally {
    l.unlock();
   }
  }
 }
 void n() {
  synchronized (a) {
   synchronized (b) {
    b.notify();
   }
  }
 }
}
