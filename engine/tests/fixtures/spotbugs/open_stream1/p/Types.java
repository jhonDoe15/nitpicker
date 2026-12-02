package p;

import java.io.*;
import java.net.*;
import java.nio.file.*;
import java.util.zip.*;
import java.util.jar.*;
import java.nio.channels.*;

public class Types {
    static final String NAME = "data.bin";
    void fileOut(String n) throws IOException { FileOutputStream o = new FileOutputStream(NAME); o.write(1); }
    void fileReader(String n) throws IOException { FileReader o = new FileReader(NAME); o.read(); }
    void isr(String n) throws IOException { InputStreamReader o = new InputStreamReader(new FileInputStream(NAME)); o.read(); }
    void pw(String n) throws IOException { PrintWriter o = new PrintWriter(new FileWriter(NAME)); o.write(1); }
    void pwFile(String n) throws IOException { PrintWriter o = new PrintWriter(NAME); o.write(1); }
    void ois(String n) throws Exception { ObjectInputStream o = new ObjectInputStream(new FileInputStream(NAME)); o.readObject(); }
    void zip(String n) throws Exception { ZipInputStream o = new ZipInputStream(new FileInputStream(NAME)); o.read(); }
    void gz(String n) throws Exception { GZIPInputStream o = new GZIPInputStream(new FileInputStream(NAME)); o.read(); }
    void sock() throws Exception { Socket s = new Socket("h", 1); s.getInputStream().read(); }
    void ssock() throws Exception { ServerSocket s = new ServerSocket(1); s.accept(); }
    void filesIn(Path n) throws Exception { InputStream s = Files.newInputStream(n); s.read(); }
    void filesOut(Path n) throws Exception { OutputStream s = Files.newOutputStream(n); s.write(1); }
    void filesBr(Path n) throws Exception { BufferedReader s = Files.newBufferedReader(n); s.read(); }
    void filesBw(Path n) throws Exception { BufferedWriter s = Files.newBufferedWriter(n); s.write(1); }
    void urlOpen(URL u) throws Exception { InputStream s = u.openStream(); s.read(); }
    void urlConn(URL u) throws Exception { InputStream s = u.openConnection().getInputStream(); s.read(); }
    void raf(String n) throws Exception { RandomAccessFile s = new RandomAccessFile(NAME, "r"); s.read(); }
    void zipFile(String n) throws Exception { ZipFile s = new ZipFile(NAME); s.size(); }
    void jarFile(String n) throws Exception { JarFile s = new JarFile(NAME); s.size(); }
    void proc(Process p) throws Exception { InputStream s = p.getInputStream(); s.read(); }
    void sin(Socket p) throws Exception { InputStream s = p.getInputStream(); s.read(); }
    void channel(String n) throws Exception { FileChannel c = new FileInputStream(NAME).getChannel(); c.size(); }
    void chan2(Path n) throws Exception { FileChannel c = FileChannel.open(n); c.size(); }
    void sr() throws Exception { StringReader s = new StringReader("x"); s.read(); }
    void sw() throws Exception { StringWriter s = new StringWriter(); s.write(1); }
    void baos() throws Exception { ByteArrayOutputStream s = new ByteArrayOutputStream(); s.write(1); }
    void caw() throws Exception { CharArrayWriter s = new CharArrayWriter(); s.write(1); }
    void car() throws Exception { CharArrayReader s = new CharArrayReader(new char[1]); s.read(); }
    void bufBaos() throws Exception { BufferedOutputStream s = new BufferedOutputStream(new ByteArrayOutputStream()); s.write(1); }
    void psBaos() throws Exception { PrintStream s = new PrintStream(new ByteArrayOutputStream()); s.write(1); }
    void pwSw() throws Exception { PrintWriter s = new PrintWriter(new StringWriter()); s.write(1); }
    void brSr() throws Exception { BufferedReader s = new BufferedReader(new StringReader("x")); s.read(); }
    void dataBais(byte[] b) throws Exception { DataInputStream s = new DataInputStream(new ByteArrayInputStream(b)); s.read(); }
    void oosBaos() throws Exception { ObjectOutputStream s = new ObjectOutputStream(new ByteArrayOutputStream()); s.writeInt(1); }
    void psOut() throws Exception { PrintStream s = new PrintStream(System.out); s.write(1); }
    void pwOut() throws Exception { PrintWriter s = new PrintWriter(System.out); s.write(1); }
    void piped() throws Exception { PipedInputStream s = new PipedInputStream(); s.read(); }
    void scanner(String n) throws Exception { java.util.Scanner s = new java.util.Scanner(new File(NAME)); s.next(); }
    void sysIn() throws Exception { InputStream s = System.in; s.read(); }
    void anon() throws Exception { InputStream s = new InputStream() { public int read() { return 0; } }; s.read(); }
    void bufOfParam(InputStream in) throws Exception { BufferedInputStream s = new BufferedInputStream(in); s.read(); }
    void bufOfCall(Process p) throws Exception { BufferedReader s = new BufferedReader(new InputStreamReader(p.getInputStream())); s.read(); }
    void zipOut(String n) throws Exception { ZipOutputStream s = new ZipOutputStream(new FileOutputStream(NAME)); s.finish(); }
    void inflater(InputStream i) throws Exception { InflaterInputStream s = new InflaterInputStream(i); s.read(); }
    void cl(ClassLoader l, String n) throws Exception { InputStream s = l.getResourceAsStream(NAME); s.read(); }
    void cl2(String n) throws Exception { InputStream s = Types.class.getResourceAsStream(NAME); s.read(); }
}
