package p; import java.io.*;
public class TB9 {
int c(FileInputStream in, int k) throws IOException { int r = in.read(); int n = 0; while (k-- > 0) { if ((byte) r == -1) n++; if (k == 3) { r = 7; } } return n; }
}
