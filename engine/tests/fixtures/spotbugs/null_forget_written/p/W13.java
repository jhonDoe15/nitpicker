package p;
public class W13 { String f; void log(Object o) {} void w() { f = "a"; } int t() { if (f == null) { new Object().hashCode(); } return f.length(); } int u() { if (f == null) { synchronized (this) { log2(); } } return f.length(); } static void log2() {} }
