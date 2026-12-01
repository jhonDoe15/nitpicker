package p; import java.io.*;
public final class TA3 {
static final FileInputStream IN = open(); static FileInputStream open() { return null; }
{ try { byte b; while ((b = (byte) IN.read()) != -1) { System.out.print(b); } } catch (IOException e) { } }
TA3() { }
TA3(int k) { this(); System.out.print(k); }
TA3(String s) { System.out.print(s); }
}
