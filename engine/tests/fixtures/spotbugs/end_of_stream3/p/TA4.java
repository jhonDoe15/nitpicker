package p; import java.io.*;
public final class TA4 {
static final FileInputStream IN = open(); static FileInputStream open() { return null; }
static { try { byte b; while ((b = (byte) IN.read()) != -1) { System.out.print(b); } } catch (IOException e) { } }
}
