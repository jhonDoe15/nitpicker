package g10;
@interface SuppressFBWarnings { String[] value() default {}; }
@SuppressFBWarnings({"RCN_REDUNDANT_NULLCHECK_WOULD_HAVE_BEEN_A_NPE"}) class C {
 private static Object shared;
 static void a() {
  synchronized (shared) {
   shared = null;
   if (shared == null) {
    System.out.println("none");
   }
  }
 }
 static void b() {
  synchronized (shared) {
   System.out.println("held");
   if (shared == null) {
    System.out.println("none");
   }
  }
 }
 static void c() {
  synchronized (shared) {
   synchronized (C.class) {
    if (shared == null) {
     System.out.println("none");
    }
   }
  }
 }
 static boolean d() {
  synchronized (shared) {
   return shared == null || shared.hashCode() == 0;
  }
 }
}
