package g02;
@interface SuppressFBWarnings { String[] value() default {}; }
@SuppressFBWarnings({"ML_SYNC_ON_FIELD_TO_GUARD_CHANGING_THAT_FIELD", "RCN_REDUNDANT_NULLCHECK_WOULD_HAVE_BEEN_A_NPE"}) class C {
 private static Object shared;
 private Object field;
 void a() {
  synchronized (shared) {
   if (shared == null) {
    shared = new Object();
   }
  }
 }
 void b() {
  synchronized (this.field) {
   if (this.field == null) {
    this.field = new Object();
   }
  }
 }
}
