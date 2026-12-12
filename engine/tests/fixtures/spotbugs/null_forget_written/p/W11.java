package p;
public class W11 { String f; void log(Object o) {} W11() { f = "a"; } W11(int x) { this(); f = null; } int t() { if (f == null) { log(1); } return f.length(); } }
