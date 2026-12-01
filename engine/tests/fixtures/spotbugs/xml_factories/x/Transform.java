package x;

import java.io.InputStream;
import java.io.StringWriter;
import java.util.function.Supplier;
import javax.xml.XMLConstants;
import javax.xml.transform.Source;
import javax.xml.transform.Templates;
import javax.xml.transform.Transformer;
import javax.xml.transform.TransformerFactory;
import javax.xml.transform.sax.SAXTransformerFactory;
import javax.xml.transform.stream.StreamSource;

public class Transform {
    TransformerFactory field = TransformerFactory.newInstance();

    Transformer plain(Source s) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        return f.newTransformer(s);
    }

    Transformer noArg() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        return f.newTransformer();
    }

    Templates templates(Source s) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        return f.newTemplates(s);
    }

    Transformer dtdOnly(Source s) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        return f.newTransformer(s);
    }

    Transformer stylesheetOnly(Source s) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "");
        return f.newTransformer(s);
    }

    Transformer both(Source s) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "");
        return f.newTransformer(s);
    }

    Transformer bothLiteral(Source s) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute("http://javax.xml.XMLConstants/property/accessExternalDTD", "");
        f.setAttribute("http://javax.xml.XMLConstants/property/accessExternalStylesheet", "");
        return f.newTransformer(s);
    }

    Transformer bothAllowed(Source s) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "all");
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "file");
        return f.newTransformer(s);
    }

    Transformer secure(Source s) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        return f.newTransformer(s);
    }

    Transformer secureOff(Source s) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, false);
        return f.newTransformer(s);
    }

    Transformer secureAndDtd(Source s) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        return f.newTransformer(s);
    }

    Transformer secureAndStyle(Source s) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "");
        return f.newTransformer(s);
    }

    Transformer afterwards(Source s) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        Transformer t = f.newTransformer(s);
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "");
        return t;
    }

    Transformer lambda(Source s) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        Supplier<Transformer> make = () -> {
            try {
                return f.newTransformer(s);
            } catch (Exception e) {
                return null;
            }
        };
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "");
        return make.get();
    }

    Transformer fromField(Source s) throws Exception {
        return field.newTransformer(s);
    }

    Transformer fromParameter(TransformerFactory f, Source s) throws Exception {
        return f.newTransformer(s);
    }

    Transformer fromParameterSecure(TransformerFactory f, Source s) throws Exception {
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "");
        return f.newTransformer(s);
    }

    void twoOnALine(Source a, Source b) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.newTransformer(a); f.newTransformer(b);
    }

    void twoLines(Source a, Source b) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.newTransformer(a);
        f.newTemplates(b);
    }

    void mixedOnALine(Source a) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.newTransformer(a); f.newTemplates(a);
    }

    Transformer chained(Source s) throws Exception {
        return TransformerFactory.newInstance().newTransformer(s);
    }

    Transformer sax(Source s) throws Exception {
        SAXTransformerFactory f = (SAXTransformerFactory) SAXTransformerFactory.newInstance();
        return f.newTransformer(s);
    }

    Object saxHandler() throws Exception {
        SAXTransformerFactory f = (SAXTransformerFactory) SAXTransformerFactory.newInstance();
        return f.newTransformerHandler();
    }

    Object saxTemplatesHandler() throws Exception {
        SAXTransformerFactory f = (SAXTransformerFactory) SAXTransformerFactory.newInstance();
        return f.newTemplatesHandler();
    }

    Object saxFilter(Source s) throws Exception {
        SAXTransformerFactory f = (SAXTransformerFactory) SAXTransformerFactory.newInstance();
        return f.newXMLFilter(s);
    }

    Object saxSecure(Source s) throws Exception {
        SAXTransformerFactory f = (SAXTransformerFactory) SAXTransformerFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "");
        return f.newTransformer(s);
    }

    Object newInstanceOnly() {
        return TransformerFactory.newInstance();
    }

    Object newInstanceWithClass() {
        return TransformerFactory.newInstance("com.sun.org.apache.xalan.internal.xsltc.trax.TransformerFactoryImpl", null);
    }

    String run(InputStream in) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        Transformer t = f.newTransformer(new StreamSource(in));
        StringWriter w = new StringWriter();
        return w.toString() + t;
    }
}
