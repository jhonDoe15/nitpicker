package p; import java.io.*;
public final class TA9 {
static final FileInputStream IN = open(); static FileInputStream open() { return null; }
public TA9() throws IOException { }
{ try { byte b; while ((b = (byte) IN.read()) != -1) { System.out.print(b); } } catch (IOException e) { } }
private final int k = ((byte) IN.read()) == -1 ? 1 : 0;
public TA9(int j) throws IOException { this(); }
public int k() { return k; }
}
