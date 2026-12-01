package g05;
@interface SuppressFBWarnings { String[] value() default {}; }
class C {
 private Object field;
 void a() {
  synchronized (field) {
   Runnable r = () -> {
    if (field == null) {
     System.out.println("none");
    }
   };
   r.run();
  }
 }
 synchronized void b() {
  if (field == null) {
   field = new Object();
  }
 }
 void c() {
  synchronized (this) {
   if (field == null) {
    field = new Object();
   }
  }
 }
}
