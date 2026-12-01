package g01;
@interface SuppressFBWarnings { String[] value() default {}; }
@SuppressFBWarnings({"ML_SYNC_ON_FIELD_TO_GUARD_CHANGING_THAT_FIELD", "RCN_REDUNDANT_NULLCHECK_WOULD_HAVE_BEEN_A_NPE"}) class C {
 private Object field;
 void a() {
  synchronized (field) {
   if (field == null) {
    field = new Object();
   }
  }
 }
 void b() {
  synchronized (field) {
   if (field != null) {
    System.out.println(field);
   }
  }
 }
}
