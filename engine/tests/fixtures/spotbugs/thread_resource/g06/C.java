package g06;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicReference;
import java.util.concurrent.locks.ReentrantLock;
class C implements Runnable {
 private final StringBuffer buffer = new StringBuffer();
 private final StringBuilder builder = new StringBuilder();
 private final ConcurrentHashMap<String, Integer> map = new ConcurrentHashMap<>();
 private final AtomicInteger counter = new AtomicInteger();
 private final AtomicReference<String> ref = new AtomicReference<>("");
 private final ReentrantLock lock = new ReentrantLock();
 public void run() {
  buffer.append("a").append("b");
  builder.append("a").append("b");
  map.put("a", 1);
  counter.set(counter.get() + 1);
  ref.set(ref.get() + "x");
  lock.lock();
  lock.unlock();
 }
 synchronized void sync() {
  buffer.append("a").append("b");
  builder.append("x").append("y");
 }
 void plain() {
  buffer.append("a").append("b");
  buffer.append(buffer.length());
  counter.incrementAndGet();
  counter.set(counter.get() + 1);
 }
}
