package g04;
@interface SuppressFBWarnings { String[] value() default {}; }
@SuppressFBWarnings({"RCN_REDUNDANT_NULLCHECK_WOULD_HAVE_BEEN_A_NPE", "UWF_UNWRITTEN_FIELD"}) class C {
 private Object field;
 void a() {
  Object copy = field;
  synchronized (copy) {
   if (copy == null) {
    System.out.println("none");
   }
  }
 }
 void b() {
  if (field == null) {
   return;
  }
  synchronized (field) {
   System.out.println(field);
  }
 }
 void c() {
  synchronized (field) {
   System.out.println(field);
  }
  if (field == null) {
   System.out.println("none");
  }
 }
}
