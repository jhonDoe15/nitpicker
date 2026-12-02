package x;

import javax.xml.XMLConstants;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.transform.TransformerFactory;
import javax.xml.validation.SchemaFactory;

public class Values {
    static final String DTD = XMLConstants.ACCESS_EXTERNAL_DTD;
    static String loose = XMLConstants.ACCESS_EXTERNAL_DTD;
    String named;
    String emptyField = "";

    void dtdFileStyleEmpty() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "file");
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "");
    }

    void dtdEmptyStyleAll() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "all");
    }

    void dtdSpace() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, " ");
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, " ");
    }

    void valuesNull() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, null);
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, null);
    }

    void valuesParameter(String v) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, v);
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, v);
    }

    void valuesField() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, emptyField);
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, emptyField);
    }

    void valuesHttp() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "http");
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "http");
    }

    void valuesObject() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, new Object());
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, new Object());
    }

    void namesFinalLocal() throws Exception {
        final String a = XMLConstants.ACCESS_EXTERNAL_DTD;
        final String b = XMLConstants.ACCESS_EXTERNAL_STYLESHEET;
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(a, "");
        f.setAttribute(b, "");
    }

    void namesPlainLocal() throws Exception {
        String a = XMLConstants.ACCESS_EXTERNAL_DTD;
        String b = XMLConstants.ACCESS_EXTERNAL_STYLESHEET;
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(a, "");
        f.setAttribute(b, "");
    }

    void namesParameter(String a, String b) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(a, "");
        f.setAttribute(b, "");
    }

    void namesField() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(loose, "");
        f.setAttribute(named, "");
    }

    void namesLowerCase() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute("http://javax.xml.xmlconstants/property/accessexternaldtd", "");
        f.setAttribute("http://javax.xml.xmlconstants/property/accessexternalstylesheet", "");
    }

    void namesOther() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute("indent-number", 2);
        f.setAttribute("other", "");
    }

    void namesAfterPrint() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        System.out.println(XMLConstants.ACCESS_EXTERNAL_DTD);
        f.setAttribute(named, "");
        System.out.println(XMLConstants.ACCESS_EXTERNAL_STYLESHEET);
        f.setAttribute(named, "");
    }

    void documentFactory() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        DocumentBuilderFactory d = DocumentBuilderFactory.newInstance();
        d.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        d.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "");
    }

    void schemaProperty() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        SchemaFactory d = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI);
        d.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        d.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
    }

    void otherFactoryInstance() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        TransformerFactory g = TransformerFactory.newInstance();
        g.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        g.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "");
    }

    void secureVariable(boolean on) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, on);
    }

    void secureLiteral() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setFeature("http://javax.xml.XMLConstants/feature/secure-processing", true);
    }

    void secureThenOff() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, false);
    }

    void secureOnDocument() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        DocumentBuilderFactory d = DocumentBuilderFactory.newInstance();
        d.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
    }

    void otherFeature() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
    }

    void secureInLambda() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        Runnable r = () -> {
            try {
                f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
            } catch (Exception e) {
                throw new IllegalStateException(e);
            }
        };
        r.run();
    }

    void attributesInLambda() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        Runnable r = () -> {
            f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "");
            f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "");
        };
        r.run();
    }

    TransformerFactory made() throws Exception {
        return TransformerFactory.newInstance();
    }

    void helperConfigures() throws Exception {
        TransformerFactory f = made();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
    }

    void twoFactoriesOneConfig() throws Exception {
        TransformerFactory a = TransformerFactory.newInstance();
        TransformerFactory b = TransformerFactory.newInstance();
        a.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
    }

    void withLoader() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance("x.Missing", getClass().getClassLoader());
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
    }

    void withLoaderBare() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance("x.Missing", getClass().getClassLoader());
    }

    void defaultInstance() throws Exception {
        TransformerFactory f = TransformerFactory.newDefaultInstance();
    }

    void defaultNetInstance() throws Exception {
        TransformerFactory f = TransformerFactory.newDefaultInstance();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
    }

    void attributeTwiceDtd() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "all");
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "");
    }

    void attributeStringOnly() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        System.out.println("x");
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "");
    }

    void swappedValues() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, XMLConstants.ACCESS_EXTERNAL_STYLESHEET);
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, XMLConstants.ACCESS_EXTERNAL_DTD);
    }

    static class MyFactory extends TransformerFactory {
        public javax.xml.transform.Transformer newTransformer(javax.xml.transform.Source s) { return null; }
        public javax.xml.transform.Transformer newTransformer() { return null; }
        public javax.xml.transform.Templates newTemplates(javax.xml.transform.Source s) { return null; }
        public javax.xml.transform.Source getAssociatedStylesheet(javax.xml.transform.Source a, String b, String c, String d) { return null; }
        public void setURIResolver(javax.xml.transform.URIResolver r) { }
        public javax.xml.transform.URIResolver getURIResolver() { return null; }
        public void setFeature(String n, boolean v) { }
        public boolean getFeature(String n) { return false; }
        public void setAttribute(String n, Object v) { }
        public Object getAttribute(String n) { return null; }
        public void setErrorListener(javax.xml.transform.ErrorListener l) { }
        public javax.xml.transform.ErrorListener getErrorListener() { return null; }
    }

    void subclassStatic() {
        TransformerFactory f = MyFactory.newInstance();
    }

    void subclassSetsOwn() throws Exception {
        MyFactory f = new MyFactory();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        TransformerFactory g = TransformerFactory.newInstance();
    }

    static {
        TransformerFactory.newInstance();
    }

    static final TransformerFactory SHARED = TransformerFactory.newInstance();

    Values() throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
    }
}
