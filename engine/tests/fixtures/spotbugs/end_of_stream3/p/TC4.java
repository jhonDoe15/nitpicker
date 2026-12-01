package p; import java.io.*;
public class TC4 {
int c(FileInputStream in, int k) throws IOException { int r = in.read(); byte b = (byte) r; int n = 0; while (k-- > 0) { r = 7; if (b == -1) n++; } return n + r; }
}
