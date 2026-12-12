package javax.servlet.http;

public class HttpServletResponseWrapper implements HttpServletResponse {
    public void setContentType(String type) {}
    public java.io.PrintWriter getWriter() { return null; }
    public javax.servlet.ServletOutputStream getOutputStream() { return null; }
    public void addCookie(Cookie cookie) {}
    public void sendError(int code, String message) {}
    public void setHeader(String name, String value) {}
    public void addHeader(String name, String value) {}
    public void setIntHeader(String name, int value) {}
    public void setStatus(int code, String message) {}
}
