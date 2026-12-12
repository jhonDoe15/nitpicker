package p;
public class W1 { String f; void log(Object o) {} int t() { if (f == null) { log(1); } return f.length(); } }
class W1b { void w(W1 o) { o.f = "a"; } }
