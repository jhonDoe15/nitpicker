package p; import java.io.*;
public final class TA6 {
static final FileInputStream IN = open(); static FileInputStream open() { return null; }
{ try { byte b; while ((b = (byte) IN.read()) != -1) { System.out.print(b); } } catch (IOException e) { } }
public TA6() throws IOException { byte c; while ((c = (byte) IN.read()) != -1) { System.out.print(c); } }
}
