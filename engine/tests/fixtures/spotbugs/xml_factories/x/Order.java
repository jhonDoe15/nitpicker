package x;

import javax.xml.XMLConstants;
import javax.xml.transform.Source;
import javax.xml.transform.TransformerFactory;
import javax.xml.validation.Schema;
import javax.xml.validation.SchemaFactory;
import javax.xml.validation.Validator;

public class Order {
    static final String LANG = XMLConstants.W3C_XML_SCHEMA_NS_URI;
    String named;

    void transformPrintedThenVariable(Object v) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        System.out.println(XMLConstants.ACCESS_EXTERNAL_DTD);
        f.setAttribute(named, v);
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "");
    }

    void transformPrintedThenOther() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        System.out.println(XMLConstants.ACCESS_EXTERNAL_DTD);
        f.setAttribute(named, "all");
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "");
    }

    void transformOtherStringThenVariable(Object v) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        System.out.println("note");
        f.setAttribute(named, v);
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "");
    }

    void transformSecureConditional(boolean on) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, on ? true : false);
    }

    void transformSecureConditionalReversed(boolean on) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, on ? false : true);
    }

    void transformSecureNot(boolean on) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, !on);
    }

    void transformSecureAnd(boolean on, boolean other) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, on && other);
    }

    void transformSecureCall(boolean on) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, Boolean.FALSE);
    }

    void transformSecureCompare(int n) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, n > 3);
    }

    Schema schemaDtdVariable(Source s, Object v) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, v);
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
        return f.newSchema(s);
    }

    Schema schemaAllThenEmpty(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "all");
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
        return f.newSchema(s);
    }

    Schema schemaSecureThenOff(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, false);
        return f.newSchema(s);
    }

    Schema schemaSecureThenVariable(Source s, boolean on) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, on);
        return f.newSchema(s);
    }

    Schema schemaSecureBoxed(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, Boolean.TRUE);
        return f.newSchema(s);
    }

    Schema schemaSecureTernary(Source s, boolean on) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, on ? false : true);
        return f.newSchema(s);
    }

    Schema schemaSecurePrinted(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        System.out.println(XMLConstants.FEATURE_SECURE_PROCESSING);
        f.setFeature(named, true);
        return f.newSchema(s);
    }

    Schema schemaSecureNot(Source s, boolean on) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, !on);
        return f.newSchema(s);
    }

    void validatorAllThenEmpty(Validator v, Source s) throws Exception {
        v.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "all");
        v.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        v.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
        v.validate(s);
    }

    void validatorEmptyThenAll(Validator v, Source s) throws Exception {
        v.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        v.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
        v.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "all");
        v.validate(s);
    }

    void validatorSecureThenOff(Validator v, Source s) throws Exception {
        v.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        v.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, false);
        v.validate(s);
    }

    void validatorSecureBoxed(Validator v, Source s) throws Exception {
        v.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, Boolean.TRUE);
        v.validate(s);
    }

    void validatorNames(Validator v, Source s) throws Exception {
        v.setProperty(named, "");
        v.setProperty(named, "");
        v.validate(s);
    }

    void validatorTransformerStyle(Validator v, Source s) throws Exception {
        v.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        v.setProperty(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "");
        v.validate(s);
    }
}
