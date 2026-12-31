package p;

import com.opensymphony.xwork2.ognl.OgnlUtil;
import com.opensymphony.xwork2.util.TextParseUtil;
import com.opensymphony.xwork2.util.ValueStack;
import java.util.Map;
import org.jboss.seam.log.Log;

public class Expressions {
    void ognl(OgnlUtil util, Map<String, Object> map, String text) {
        util.setProperties(map, this);
        util.setValue(text, map, this, "v");
        util.getValue(text, map, this);
        util.compile(text);
        util.compile(text, map);
        util.compile("a.b");
        util.getValue("a.b", map, this);
    }

    void stack(ValueStack stack, String text) {
        stack.findValue(text);
        stack.findString(text);
        stack.setValue(text, this);
        stack.setValue("a.b", text);
        TextParseUtil.translateVariables('$', text, stack);
    }

    void seam(Log log, String text, Exception e) {
        log.info(text);
        log.error(text, e);
        log.warn(text, e);
        log.info("user {0}", text);
        log.error("user " + text, e);
    }
}
