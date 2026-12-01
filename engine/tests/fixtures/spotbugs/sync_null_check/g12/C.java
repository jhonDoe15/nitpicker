package g12;
@interface SuppressFBWarnings { String[] value() default {}; }
@SuppressFBWarnings({"RCN_REDUNDANT_NULLCHECK_WOULD_HAVE_BEEN_A_NPE"}) class C {
 private static Object shared;
 static void a() {
  synchronized (shared) {
   Object copy = shared;
   if (copy == null) {
    System.out.println("none");
   }
  }
 }
 static void b() {
  synchronized (shared) {
   for (; shared == null;) {
    System.out.println("none");
   }
  }
 }
 static boolean c() {
  synchronized (shared) {
   return shared == null
     || shared.hashCode() == 0;
  }
 }
 static void d() {
  synchronized (shared) {
   assert shared != null;
  }
 }
 static void e() {
  synchronized (shared) {
   {
    if (shared == null) {
     System.out.println("none");
    }
   }
  }
 }
 static void f() {
  synchronized (shared) {
   if (shared instanceof String) {
    System.out.println("string");
   }
  }
 }
}
