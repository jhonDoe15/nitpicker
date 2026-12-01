package x;

import java.io.File;
import javax.xml.XMLConstants;
import javax.xml.transform.Source;
import javax.xml.validation.Schema;
import javax.xml.validation.SchemaFactory;
import javax.xml.validation.Validator;

public class Schemas {
    static final String LANG = XMLConstants.W3C_XML_SCHEMA_NS_URI;
    SchemaFactory field = SchemaFactory.newInstance(LANG);

    Schema plain(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        return f.newSchema(s);
    }

    Schema fromFile(File file) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        return f.newSchema(file);
    }

    Schema noArg() throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        return f.newSchema();
    }

    Schema fromArray(Source[] s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        return f.newSchema(s);
    }

    Schema dtdOnly(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        return f.newSchema(s);
    }

    Schema schemaOnly(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
        return f.newSchema(s);
    }

    Schema both(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
        return f.newSchema(s);
    }

    Schema bothLiteral(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setProperty("http://javax.xml.XMLConstants/property/accessExternalDTD", "");
        f.setProperty("http://javax.xml.XMLConstants/property/accessExternalSchema", "");
        return f.newSchema(s);
    }

    Schema bothAllowed(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "all");
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "file");
        return f.newSchema(s);
    }

    Schema secure(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        return f.newSchema(s);
    }

    Schema secureAndBoth(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
        return f.newSchema(s);
    }

    Schema afterwards(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        Schema r = f.newSchema(s);
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
        return r;
    }

    Schema fromField(Source s) throws Exception {
        return field.newSchema(s);
    }

    Schema fromParameter(SchemaFactory f, Source s) throws Exception {
        return f.newSchema(s);
    }

    void twoOnALine(Source a, Source b) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.newSchema(a); f.newSchema(b);
    }

    void twoLines(Source a, Source b) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.newSchema(a);
        f.newSchema(b);
    }

    Schema chained(Source s) throws Exception {
        return SchemaFactory.newInstance(LANG).newSchema(s);
    }

    Schema lambda(Source s) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(LANG);
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
        java.util.function.Supplier<Schema> make = () -> {
            try {
                return f.newSchema(s);
            } catch (Exception e) {
                return null;
            }
        };
        return make.get();
    }

    void validate(Schema schema, Source s) throws Exception {
        Validator v = schema.newValidator();
        v.validate(s);
    }

    void validateSecure(Schema schema, Source s) throws Exception {
        Validator v = schema.newValidator();
        v.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        v.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
        v.validate(s);
    }

    void validateTwo(Schema schema, Source s, javax.xml.transform.Result r) throws Exception {
        Validator v = schema.newValidator();
        v.validate(s, r);
    }

    void validateParameter(Validator v, Source s) throws Exception {
        v.validate(s);
    }

    void validateField(Source s) throws Exception {
        schemaValidator.validate(s);
    }

    Validator schemaValidator;
}
