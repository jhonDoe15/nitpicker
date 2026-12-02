package g05;
import java.util.concurrent.locks.Lock;
import java.util.concurrent.locks.ReentrantLock;
class C {
 final Lock lock = new ReentrantLock();
 void a() throws Exception {
  lock.lock();
  try {
   Thread.sleep(10);
  } finally {
   lock.unlock();
  }
 }
 void b() throws Exception {
  if (lock.tryLock()) {
   Thread.sleep(10);
  }
 }
}
