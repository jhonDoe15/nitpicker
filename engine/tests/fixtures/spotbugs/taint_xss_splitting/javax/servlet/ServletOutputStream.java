package javax.servlet;

public abstract class ServletOutputStream extends java.io.OutputStream {
    public void print(String text) throws java.io.IOException {}
    public void println(String text) throws java.io.IOException {}
    public void print(char value) throws java.io.IOException {}
}
