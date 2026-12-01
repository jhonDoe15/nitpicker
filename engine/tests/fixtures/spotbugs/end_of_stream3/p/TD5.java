package p; import java.io.*;
public class TD5 {
int c(FileInputStream in, int x) throws IOException { int r = in.read(); byte b = (byte) r; switch (x) { case 1: r = 5; return r; default: break; } return b == -1 ? r : 1; }
}
