package p;

import java.net.URLEncoder;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import javax.servlet.http.HttpServletRequest;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.slf4j.Marker;

public class Values {
    enum Kind { ONE, TWO }

    private static final Logger LOG = LoggerFactory.getLogger(Values.class);
    private static final String NAME = "constant";
    private static final Kind KIND = Kind.ONE;
    private String field;
    private int count;

    void constants(boolean flag) {
        LOG.info("text");
        LOG.info("text {}", NAME);
        LOG.info("a" + NAME);
        LOG.info(flag ? "one" : "other");
        LOG.info("text {}", KIND);
        LOG.info("text {}", (Object) null);
    }

    void numbers(int number, long other, Integer boxed, boolean flag, double real, char letter) {
        LOG.info("text {}", number);
        LOG.info("text {}", other);
        LOG.info("text {}", boxed);
        LOG.info("text {}", flag);
        LOG.info("text {}", real);
        LOG.info("text {}", letter);
        LOG.info("text {} {}", number, other);
        LOG.info("text {} {} {}", number, other, flag);
        LOG.info("text {}", count);
        LOG.info("text " + number);
        LOG.info(String.valueOf(number));
        LOG.info("text {}", Integer.valueOf(number));
        LOG.info("text {}", Long.valueOf(other));
        LOG.info("text {}", number + 1);
    }

    void unknown(String text, Object value, List<String> list, Map<String, String> map, UUID id, Kind kind) {
        LOG.info(text);
        LOG.info("text {}", text);
        LOG.info("text {}", value);
        LOG.info("text {}", field);
        LOG.info("text {}", this);
        LOG.info("text {}", list);
        LOG.info("text {}", list.size());
        LOG.info("text {}", map.get("a"));
        LOG.info("text {}", id);
        LOG.info("text {}", kind);
        LOG.info("text {}", kind.name());
        LOG.info("text {}", value.getClass());
        LOG.info("text {}", value.getClass().getName());
        LOG.info("text {}", text.length());
        LOG.info("text {}", text.trim());
        LOG.info("text {}", System.nanoTime());
        LOG.info("text {}", Thread.currentThread().getName());
        LOG.info("text {}", new Object());
        LOG.info("text {}", new int[] {1});
        LOG.info("text " + text);
        LOG.info("text " + text + " " + value);
    }

    void several(String text, String other, Marker marker, Throwable cause) {
        LOG.info("text {} {}", text, "constant");
        LOG.info("text {} {}", "constant", text);
        LOG.info("text {} {}", text, other);
        LOG.info("text {} {} {}", text, other, 1);
        LOG.info("text {} {} {}", 1, "b", 2);
        LOG.info("text {} {} {}", 1, "b", NAME);
        LOG.info("text", cause);
        LOG.info(text, cause);
        LOG.info(marker, "text");
        LOG.info(marker, text);
        LOG.error("text {} {}", text, cause);
        LOG.error("text {} {}", "a", cause);
        LOG.error("text {}", cause.getMessage(), cause);
        LOG.error("text {}", cause.toString(), cause);
        LOG.error("text " + cause.getMessage(), cause);
        LOG.error(cause.getMessage(), cause);
    }

    void tainted(HttpServletRequest request) {
        LOG.info(request.getParameter("a"));
        LOG.info("text {}", request.getParameter("a"));
        LOG.info("text " + request.getParameter("a"));
        LOG.info("text ".concat(request.getParameter("a")));
        LOG.info("text {} {}", "b", request.getHeader("a"));
        LOG.info("text {} {}", request.getHeader("a"), "b");
        LOG.info("text {} {} {}", request.getHeader("a"), "b", 1);
        LOG.info(String.format("text %s", request.getParameter("a")));
        LOG.info(new StringBuilder("text ").append(request.getParameter("a")).toString());
        LOG.info("text {}", request);
        LOG.info("text {}", request.getSession().getId());
        LOG.info("text {}", request.getRequestURI());
    }

    void cleaned(HttpServletRequest request, String text) throws Exception {
        String value = request.getParameter("a");
        LOG.info(value.replace("\r", ""));
        LOG.info(value.replace("\n", ""));
        LOG.info(value.replace('\r', '_'));
        LOG.info(value.replace('\n', '_'));
        LOG.info(value.replace("\r", "").replace("\n", ""));
        LOG.info(value.replace('\n', '_').replace('\r', '_'));
        LOG.info(value.replaceAll("\r", ""));
        LOG.info(value.replaceAll("[\r\n]", ""));
        LOG.info(value.replaceAll("[\\r\\n]", ""));
        LOG.info(value.replaceAll("\\s", ""));
        LOG.info(value.replaceAll("\n", "").replaceAll("\r", ""));
        LOG.info(URLEncoder.encode(value, "UTF-8"));
        LOG.info(URLEncoder.encode(value, StandardCharsets.UTF_8));
        LOG.info(text.replace("\r", "").replace("\n", ""));
        LOG.info(text.replace("\n", ""));
        LOG.info(text.replace("\r", ""));
        LOG.info(text.replaceAll("[\r\n]", ""));
        LOG.info(URLEncoder.encode(text, "UTF-8"));
        LOG.info("text {} {}", value.replace("\n", "").replace("\r", ""), text);
        LOG.info(value.strip().replace("\n", "").replace("\r", "").trim());
        LOG.info(value.substring(1).replaceAll("[\n\r\t]", "_"));
    }
}
