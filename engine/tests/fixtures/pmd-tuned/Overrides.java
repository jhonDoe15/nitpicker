package p;
class Overrides { interface I { static String label() { return ""; } } static class C implements I { public String label() { return ""; } }
 static class P { static void s() {} private void q() {} void pk() {} } static class Q extends P { static void s() {} public void q() {} void pk() {} } }