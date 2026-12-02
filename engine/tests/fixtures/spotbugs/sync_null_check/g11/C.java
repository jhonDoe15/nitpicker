package g11;
@interface SuppressFBWarnings { String[] value() default {}; }
@SuppressFBWarnings({"RCN_REDUNDANT_NULLCHECK_WOULD_HAVE_BEEN_A_NPE", "UWF_UNWRITTEN_FIELD"}) class C {
 private static Object shared;
 static void a() {
  synchronized (shared) {
   if (null == shared) {
    System.out.println("none");
   }
  }
 }
 static boolean b() {
  synchronized (shared) {
   boolean none = shared == null;
   return none;
  }
 }
 static void c() {
  synchronized (shared) {
   while (shared == null) {
    System.out.println("none");
   }
  }
 }
 static boolean d() {
  synchronized ((C.shared)) {
   return !(C.shared != null);
  }
 }
 static Object e(boolean flag) {
  synchronized (shared) {
   return flag && shared == null ? "a" : "b";
  }
 }
 static Object f(boolean flag) {
  synchronized (shared) {
   return shared == null && flag ? "a" : "b";
  }
 }
}
