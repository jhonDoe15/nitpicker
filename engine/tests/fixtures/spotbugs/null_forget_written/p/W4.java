package p;
public class W4 { String f; void log(Object o) {} int t() { if (f == null) { log(1); } return f.length(); } }
class W4b extends W4 { void w() { f = "a"; } }
