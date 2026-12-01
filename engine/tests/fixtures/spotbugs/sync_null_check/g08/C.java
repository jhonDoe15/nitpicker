package g08;
@interface SuppressFBWarnings { String[] value() default {}; }
@SuppressFBWarnings({"RCN_REDUNDANT_NULLCHECK_WOULD_HAVE_BEEN_A_NPE"}) class C {
 private static Object shared;
 static void a() {
  synchronized (shared) {
   Runnable r = () -> {
    if (shared == null) {
     System.out.println("none");
    }
   };
   r.run();
  }
 }
 static synchronized void b() {
  if (shared == null) {
   shared = new Object();
  }
 }
 static void c() {
  synchronized (C.class) {
   if (shared == null) {
    shared = new Object();
   }
  }
 }
 static void d() {
  Object copy = shared;
  synchronized (copy) {
   if (copy == null) {
    System.out.println("none");
   }
  }
 }
}
