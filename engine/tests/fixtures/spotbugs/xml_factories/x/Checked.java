package x;

import javax.xml.XMLConstants;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.transform.Source;
import javax.xml.transform.Result;
import javax.xml.transform.TransformerFactory;
import javax.xml.validation.Schema;
import javax.xml.validation.SchemaFactory;
import javax.xml.validation.Validator;

public class Checked {
    static final String LANG = XMLConstants.W3C_XML_SCHEMA_NS_URI;
    String named;

    Schema dtdFileSchemaEmpty(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "file");
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
        return f.newSchema(s);
    }

    Schema dtdEmptySchemaAll(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "all");
        return f.newSchema(s);
    }

    Schema valuesParameter(Source s, String v) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, v);
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, v);
        return f.newSchema(s);
    }

    Schema valuesNull(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, null);
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, null);
        return f.newSchema(s);
    }

    Schema valuesHttp(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "http");
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "http");
        return f.newSchema(s);
    }

    Schema namesParameter(Source s, String a, String b) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setProperty(a, "");
        f.setProperty(b, "");
        return f.newSchema(s);
    }

    Schema namesPlainLocal(Source s) throws Exception {
        String a = XMLConstants.ACCESS_EXTERNAL_DTD;
        String b = XMLConstants.ACCESS_EXTERNAL_SCHEMA;
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setProperty(a, "");
        f.setProperty(b, "");
        return f.newSchema(s);
    }

    Schema namesFinalLocal(Source s) throws Exception {
        final String a = XMLConstants.ACCESS_EXTERNAL_DTD;
        final String b = XMLConstants.ACCESS_EXTERNAL_SCHEMA;
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setProperty(a, "");
        f.setProperty(b, "");
        return f.newSchema(s);
    }

    Schema stylesheetNames(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "");
        return f.newSchema(s);
    }

    Schema secureOff(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, false);
        return f.newSchema(s);
    }

    Schema secureVariable(Source s, boolean on) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, on);
        return f.newSchema(s);
    }

    Schema secureOnOther(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        TransformerFactory t = TransformerFactory.newInstance();
        t.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        return f.newSchema(s);
    }

    Schema otherFeature(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
        return f.newSchema(s);
    }

    Schema propsOnOther(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        SchemaFactory g = SchemaFactory.newInstance(LANG);
        g.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        g.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
        return f.newSchema(s);
    }

    Schema propsOnDocument(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        DocumentBuilderFactory g = DocumentBuilderFactory.newInstance();
        g.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        g.setAttribute(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
        return f.newSchema(s);
    }

    Schema secureInLambda(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        Runnable r = () -> {
            try {
                f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
            } catch (Exception e) {
                throw new IllegalStateException(e);
            }
        };
        r.run();
        return f.newSchema(s);
    }

    Schema newSchemaNoFactoryInMethod(SchemaFactory f, Source s) throws Exception {
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        return f.newSchema(s);
    }

    Schema newInstanceTwo(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        SchemaFactory g = SchemaFactory.newInstance(LANG);
        return g.newSchema(s);
    }

    Schema attributeNotProperty(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setFeature("http://javax.xml.XMLConstants/property/accessExternalDTD", true);
        return f.newSchema(s);
    }

    Schema secureAfterTwoCalls(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.newSchema(s);
        Schema r = f.newSchema(s);
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        return r;
    }

    Validator validatorDtd(Schema schema, Source s) throws Exception {
        Validator v = schema.newValidator();
        v.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        v.validate(s);
        return v;
    }

    Validator validatorSchema(Schema schema, Source s) throws Exception {
        Validator v = schema.newValidator();
        v.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
        v.validate(s);
        return v;
    }

    Validator validatorFile(Schema schema, Source s) throws Exception {
        Validator v = schema.newValidator();
        v.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "file");
        v.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
        v.validate(s);
        return v;
    }

    Validator validatorFeature(Schema schema, Source s) throws Exception {
        Validator v = schema.newValidator();
        v.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        v.validate(s);
        return v;
    }

    Validator validatorFeatureOff(Schema schema, Source s) throws Exception {
        Validator v = schema.newValidator();
        v.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, false);
        v.validate(s);
        return v;
    }

    Validator validatorAfter(Schema schema, Source s) throws Exception {
        Validator v = schema.newValidator();
        v.validate(s);
        v.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        v.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
        return v;
    }

    void validatorFactorySecure(Schema schema, SchemaFactory f, Source s) throws Exception {
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        schema.newValidator().validate(s);
    }

    void validatorTwo(Validator v, Source s, Result r) throws Exception {
        v.validate(s);
        v.validate(s, r);
    }

    void validatorOnALine(Validator v, Source s, Result r) throws Exception {
        v.validate(s); v.validate(s, r);
    }

    void validatorLambda(Validator v, Source s) throws Exception {
        v.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        v.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
        Runnable run = () -> {
            try {
                v.validate(s);
            } catch (Exception e) {
                throw new IllegalStateException(e);
            }
        };
        run.run();
    }

    void validatorOnSubclass(MyValidator v, Source s) throws Exception {
        v.validate(s);
    }

    static abstract class MyValidator extends Validator {
    }
}
