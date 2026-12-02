package g04;
class C {
 final Object lock = new Object();
 void n1(Object o) {
  synchronized (lock) {
   o.notify();
  }
 }
 void n2(Object o) {
  synchronized (lock) {
   o.notifyAll();
  }
 }
 void n3() {
  synchronized (lock) {
   notifyAll();
  }
 }
 void n4() {
  synchronized (lock) {
   lock.notifyAll();
   lock.notify();
  }
 }
}
