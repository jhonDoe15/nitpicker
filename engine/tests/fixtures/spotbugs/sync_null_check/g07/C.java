package g07;
@interface SuppressFBWarnings { String[] value() default {}; }
@SuppressFBWarnings({"RCN_REDUNDANT_NULLCHECK_WOULD_HAVE_BEEN_A_NPE", "UWF_UNWRITTEN_FIELD"}) class C {
 private static Object shared;
 private static Object other;
 static void a() {
  synchronized (shared) {
   if (shared != null) {
    System.out.println(shared);
   }
  }
 }
 static void b() {
  synchronized (shared) {
   if (other == null) {
    other = new Object();
   }
  }
 }
 static void c() {
  synchronized (shared) {
   System.out.println(shared);
  }
  if (shared == null) {
   System.out.println("none");
  }
 }
 static void d() {
  if (shared == null) {
   return;
  }
  synchronized (shared) {
   System.out.println(shared);
  }
 }
}
