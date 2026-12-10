package rlock;
import java.util.concurrent.locks.ReentrantLock;
public class C {
  private final ReentrantLock lock = new ReentrantLock();
  private Object f;
  public Object a() { lock.lock(); try { return f; } finally { lock.unlock(); } }
  public void b(Object o) { lock.lock(); try { f = o; } finally { lock.unlock(); } }
  public Object c() { return f; }
  public void d(Object o) { f = o; }
}
