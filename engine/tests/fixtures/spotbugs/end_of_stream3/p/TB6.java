package p; import java.io.*;
public class TB6 {
int c(FileInputStream in, boolean f) throws IOException { int r = in.read(); if (f) { r = 5; } return (byte) r == -1 ? 0 : 1; }
}
