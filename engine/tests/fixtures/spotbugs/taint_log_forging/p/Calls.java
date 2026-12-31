package p;

import java.util.function.Consumer;
import java.util.logging.Level;
import java.util.logging.Logger;
import javax.servlet.http.HttpServletRequest;
import org.slf4j.LoggerFactory;

public class Calls {
    private static final Logger LOG = Logger.getLogger("p");
    private final org.slf4j.Logger own = LoggerFactory.getLogger(Calls.class);

    void levels(String text, Throwable cause, Object value) {
        LOG.info(text);
        LOG.severe(text);
        LOG.log(Level.FINE, text);
        LOG.log(Level.FINE, "text {0}", text);
        LOG.log(Level.FINE, "text {0}", value);
        LOG.log(Level.FINE, "text {0} {1}", new Object[] {text, 1});
        LOG.log(Level.FINE, "text {0} {1}", new Object[] {"a", 1});
        LOG.log(Level.FINE, "text", cause);
        LOG.log(Level.FINE, text, cause);
        LOG.info(() -> text);
        LOG.log(Level.FINE, () -> text);
        LOG.log(Level.FINE, cause, () -> text);
        LOG.entering("a", "b", text);
        LOG.throwing(text, "b", cause);
        System.out.println(text);
        System.getLogger("a").log(System.Logger.Level.INFO, text);
    }

    void lambdas(String text) {
        Runnable run = () -> own.info("text {}", text);
        Consumer<String> consume = value -> own.info("text {}", value);
        Consumer<String> handed = own::info;
        run.run();
        consume.accept(text);
        handed.accept(text);
    }

    void handed(String value) {
        own.info("text {}", value);
    }

    void hands(HttpServletRequest request) {
        handed(request.getParameter("a"));
    }

    void constantOnly(String value) {
        own.info("text {}", value);
    }

    void handsConstant() {
        constantOnly("a");
    }

    void twice(String value) {
        twiceInner(value);
    }

    private void twiceInner(String value) {
        own.warn("text {}", value);
        own.warn("text " + value);
    }

    void handsTwice(HttpServletRequest request) {
        twice(request.getHeader("a"));
    }

    void cleanedParameter(String value) {
        own.info(value);
    }

    void handsCleaned(HttpServletRequest request) {
        cleanedParameter(request.getHeader("a").replace("\n", "").replace("\r", ""));
    }

    void loops(String[] values, Iterable<String> texts) {
        for (String value : values) {
            own.debug("text {}", value);
        }
        for (String text : texts) {
            own.debug("text {}", text);
        }
        for (int index = 0; index < values.length; index++) {
            own.debug("text {}", index);
            own.debug("text {}", values[index]);
        }
    }

    void caught(String text) {
        try {
            Integer.parseInt(text);
        } catch (NumberFormatException error) {
            own.warn("text {}", error.getMessage());
            own.warn("text", error);
            own.warn("text {}", error);
            own.info("text {} {}", "a", error.getMessage());
        }
    }

    void lines(String text, String other) {
        own.info("text {} {}",
            text,
            other);
        own.info(
            "text {}", other); own.info("same {}", text); own.info("same {}", other);
        own.info("text {}",
            other.isEmpty()
                ? text
                : other);
    }

    Calls(String text) {
        own.info("text {}", text);
    }

    static {
        LoggerFactory.getLogger(Calls.class).info("text {}", System.getProperty("a"));
        LoggerFactory.getLogger(Calls.class).info("text {}", System.getProperty("a", "b"));
        LoggerFactory.getLogger(Calls.class).info("text {}", System.getenv("a"));
        LoggerFactory.getLogger(Calls.class).info("text {}", System.currentTimeMillis());
    }
}
