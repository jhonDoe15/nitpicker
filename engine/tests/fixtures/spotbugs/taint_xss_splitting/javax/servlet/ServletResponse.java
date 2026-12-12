package javax.servlet;

public interface ServletResponse {
    void setContentType(String type);
    java.io.PrintWriter getWriter() throws java.io.IOException;
    ServletOutputStream getOutputStream() throws java.io.IOException;
}
