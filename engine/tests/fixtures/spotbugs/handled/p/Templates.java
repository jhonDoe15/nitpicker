package p;

import java.io.Writer;
import org.apache.velocity.app.Velocity;

public class Templates {
    private static final String FIXED = "Hello";

    public void render(freemarker.template.Template template, Object model, Writer out) throws Exception {
        template.process(model, out);
    }

    public void evaluate(Writer out, String text) throws Exception {
        Velocity.evaluate(null, out, "a", text);
        Velocity.evaluate(null, out, "b", FIXED);
        String local = "World";
        Velocity.evaluate(null, out, "c", local);
    }

    public void read(Writer out) throws Exception {
        Velocity.evaluate(null, out, "d", new java.io.StringReader("x"));
    }

    public void branches(Writer out, boolean one) throws Exception {
        String text = "a";
        if (one) {
            text = "b";
        }
        Velocity.evaluate(null, out, "e", text);
    }
}
