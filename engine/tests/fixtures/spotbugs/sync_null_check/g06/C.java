package g06;
@interface SuppressFBWarnings { String[] value() default {}; }
@SuppressFBWarnings({"ML_SYNC_ON_FIELD_TO_GUARD_CHANGING_THAT_FIELD", "RCN_REDUNDANT_NULLCHECK_WOULD_HAVE_BEEN_A_NPE", "UWF_NULL_FIELD"}) class C {
 private Object field;
 private final Object lock = new Object();
 Object a() {
  synchronized (field) {
   return field == null ? new Object() : field;
  }
 }
 boolean b() {
  synchronized (field) {
   return field != null && field.hashCode() > 0;
  }
 }
 void c() {
  synchronized (lock) {
   if (lock == null) {
    System.out.println("none");
   }
  }
 }
 void d() {
  synchronized (field) {
   field = null;
   if (field == null) {
    System.out.println("none");
   }
  }
 }
}
