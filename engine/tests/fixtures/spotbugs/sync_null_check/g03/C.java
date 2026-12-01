package g03;
@interface SuppressFBWarnings { String[] value() default {}; }
@SuppressFBWarnings({"RCN_REDUNDANT_NULLCHECK_WOULD_HAVE_BEEN_A_NPE"}) class C {
 private Object field;
 private Object other;
 void a(C c) {
  synchronized (c.field) {
   if (c.field == null) {
    c.field = new Object();
   }
  }
 }
 void b() {
  synchronized (field) {
   if (other == null) {
    other = new Object();
   }
  }
 }
 void c() {
  synchronized (other) {
   if (field == null) {
    field = new Object();
   }
  }
 }
}
