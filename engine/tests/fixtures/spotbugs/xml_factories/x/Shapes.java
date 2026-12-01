package x;

import java.util.function.Supplier;
import javax.xml.XMLConstants;
import javax.xml.transform.Source;
import javax.xml.transform.TransformerFactory;
import javax.xml.transform.sax.SAXTransformerFactory;
import javax.xml.validation.Schema;
import javax.xml.validation.SchemaFactory;

public class Shapes {
    static final String LANG = XMLConstants.W3C_XML_SCHEMA_NS_URI;
    static final String EMPTY = "";
    static final boolean YES = true;
    String named;

    void secureThenOther() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        f.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
    }

    void secureThenVariable(boolean on) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, on);
    }

    void variableThenSecure(boolean on) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, on);
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
    }

    void secureThenNamed(boolean on) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        f.setFeature(named, true);
    }

    void secureBoxed() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, Boolean.TRUE);
    }

    void secureConstantField() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, YES);
    }

    void secureNegated() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, !false);
    }

    void secureTernary(boolean on) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, on ? true : true);
    }

    void securePrinted() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        System.out.println(XMLConstants.FEATURE_SECURE_PROCESSING);
        f.setFeature(named, true);
    }

    void secureStringBetween() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, "yes".isEmpty());
    }

    void dtdThenOther() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        f.setAttribute("other", "");
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "");
    }

    void dtdThenVariable(Object v) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, v);
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "");
    }

    void dtdVariableThenEmpty(Object v) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, v);
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "");
    }

    void dtdAllThenEmpty() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "all");
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "");
    }

    void emptyConstant() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, EMPTY);
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, EMPTY);
    }

    void joinedName() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute("http://javax.xml.XMLConstants/property/" + "accessExternalDTD", "");
        f.setAttribute("http://javax.xml.XMLConstants/property/" + "accessExternalStylesheet", "");
    }

    void runtimeJoinedName(String part) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute("http://javax.xml.XMLConstants/property/" + part, "");
        f.setAttribute("http://javax.xml.XMLConstants/property/" + part, "");
    }

    void twoOnALine() {
        TransformerFactory.newInstance(); TransformerFactory.newInstance();
    }

    void twoLines() {
        TransformerFactory.newInstance();
        TransformerFactory.newInstance();
    }

    void split() throws Exception {
        TransformerFactory f = TransformerFactory
            .newInstance();
    }

    void splitArgs() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance(
            "x.Missing",
            null);
    }

    void inLambda() throws Exception {
        Supplier<TransformerFactory> make = () -> TransformerFactory.newInstance();
        make.get();
    }

    void inLambdaConfigured() throws Exception {
        Supplier<TransformerFactory> make = () -> {
            TransformerFactory f = TransformerFactory.newInstance();
            try {
                f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
            } catch (Exception e) {
                throw new IllegalStateException(e);
            }
            return f;
        };
        make.get();
    }

    void inLambdaConfiguredOutside() throws Exception {
        TransformerFactory g = TransformerFactory.newInstance();
        g.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        Supplier<TransformerFactory> make = () -> TransformerFactory.newInstance();
        make.get();
    }

    Object anonymous() {
        return new Object() {
            Object make() {
                return TransformerFactory.newInstance();
            }
        };
    }

    void saxWritten() throws Exception {
        Object a = SAXTransformerFactory.newInstance();
        Object b = TransformerFactory.newInstance();
    }

    void saxInstanceCall(SAXTransformerFactory f) throws Exception {
        Object a = f.newInstance();
    }

    Schema subclassFactory(MySchemas f, Source s) throws Exception {
        return f.newSchema(s);
    }

    Schema factoryFromSubclassSecure(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        f.setFeature("other", true);
        return f.newSchema(s);
    }

    Schema propertyLastWins(Source s, Object v) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "all");
        return f.newSchema(s);
    }

    Schema propertyPrinted(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        System.out.println(XMLConstants.ACCESS_EXTERNAL_DTD);
        f.setProperty(named, "");
        System.out.println(XMLConstants.ACCESS_EXTERNAL_SCHEMA);
        f.setProperty(named, "");
        return f.newSchema(s);
    }

    abstract static class MySchemas extends SchemaFactory {
    }
}
