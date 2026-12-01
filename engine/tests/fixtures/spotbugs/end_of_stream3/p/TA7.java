package p; import java.io.*;
public final class TA7 {
static final FileInputStream IN = open(); static FileInputStream open() { return null; }
TA7() { }
TA7(int k) { System.out.print(k); }
{ try { byte b; while ((b = (byte) IN.read()) != -1) { System.out.print(b); } } catch (IOException e) { } }
}
