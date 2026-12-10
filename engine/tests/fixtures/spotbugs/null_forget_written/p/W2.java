package p;
public class W2 { String f; void log(Object o) {} Runnable r = () -> { f = "a"; }; int t() { if (f == null) { log(1); } return f.length(); } }
