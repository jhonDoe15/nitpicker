package p; import java.io.*;
public class TB7 {
int c(FileInputStream in, boolean f) throws IOException { int r = in.read(); if (f) { r = 5; return r; } return (byte) in.read() == -1 ? r : 1; }
}
