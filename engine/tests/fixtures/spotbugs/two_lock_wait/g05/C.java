package g05;
import java.util.concurrent.locks.ReentrantLock;
class C {
 final ReentrantLock l = new ReentrantLock();
 final Object a = new Object();
 final Object b = new Object();
 void w() throws InterruptedException {
  l.lock();
  try {
   synchronized (b) {
    while (!Thread.interrupted()) { b.wait(); }
   }
  } finally {
   l.unlock();
  }
 }
 void n() {
  l.lock();
  synchronized (a) {
   a.notify();
  }
  l.unlock();
 }
}
