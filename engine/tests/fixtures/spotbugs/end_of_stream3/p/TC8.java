package p; import java.io.*;
public class TC8 {
int c(FileInputStream in, int k) throws IOException { int r = in.read(); byte b = (byte) r; int n = 0; while (k-- > 0) { if (n > 3) { r = 7; continue; } if (b == -1) n++; } return n + r; }
}
