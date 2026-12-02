package p; import java.io.*;
public class TB8 {
int c(FileInputStream in, boolean f) throws IOException { int r = in.read(); byte b = (byte) r; if (f) { r = 5; return 1; } return b == -1 ? 0 : 1; }
}
