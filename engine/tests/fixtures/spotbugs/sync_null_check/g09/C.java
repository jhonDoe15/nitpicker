package g09;
@interface SuppressFBWarnings { String[] value() default {}; }
@SuppressFBWarnings({"UWF_UNWRITTEN_FIELD"}) class Holder {
 static Object value;
}
@SuppressFBWarnings({"RCN_REDUNDANT_NULLCHECK_WOULD_HAVE_BEEN_A_NPE", "UWF_UNWRITTEN_FIELD"}) class C {
 private static Object shared;
 static boolean a() {
  synchronized (shared) {
   return shared == null;
  }
 }
 static void b() {
  synchronized (Holder.value) {
   if (Holder.value == null) {
    System.out.println("none");
   }
  }
 }
 static void c() {
  synchronized (shared) {
   if (Holder.value == null) {
    System.out.println("none");
   }
  }
 }
 void d() {
  synchronized (shared) {
   if (shared == null) {
    System.out.println("none");
   }
  }
 }
}
