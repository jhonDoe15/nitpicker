package p; import java.io.*;
public class TB1 {
int c(FileInputStream in, boolean f) throws IOException { int r = in.read(); if (f) { r = 5; return 1; } byte b = (byte) r; return b == -1 ? 0 : 1; }
}
