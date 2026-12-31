package jakarta.servlet.http;

public interface HttpServletResponse {
    void addHeader(String name, String value);
    void setHeader(String name, String value);
}
