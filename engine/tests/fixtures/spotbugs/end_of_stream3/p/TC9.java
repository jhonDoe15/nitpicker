package p; import java.io.*;
public class TC9 {
int c(FileInputStream in, boolean f) throws IOException { int r = in.read(); byte b = (byte) r; if (f) { r = 5; throw new IOException(); } return b == -1 ? 0 : 1; }
}
