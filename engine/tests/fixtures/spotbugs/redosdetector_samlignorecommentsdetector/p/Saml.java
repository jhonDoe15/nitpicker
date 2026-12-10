package p;

import org.opensaml.xml.parse.BasicParserPool;

public class Saml {
    static final boolean NO = false;
    void s1() { BasicParserPool p = new BasicParserPool(); p.setIgnoreComments(false); }
    void s2() { new BasicParserPool().setIgnoreComments(true); }
    void s3(boolean b) { new BasicParserPool().setIgnoreComments(b); }
    void s5() { new BasicParserPool().setNamespaceAware(false); }
    void s6() { new net.shibboleth.utilities.java.support.xml.BasicParserPool().setIgnoreComments(false); }
    void s7() { new org.opensaml.xml.parse.StaticBasicParserPool().setIgnoreComments(false); }
    void s8() { new org.opensaml.xml.parse.Sub().setIgnoreComments(false); }
    void s9() { new BasicParserPool().setIgnoreComments(NO); }
    void s10() { boolean b = false; new BasicParserPool().setIgnoreComments(b); }
    void s11() { new BasicParserPool().setIgnoreComments(Boolean.FALSE); }
    void s12() { new BasicParserPool().setIgnoreComments(1 > 2); }
    void s13() { BasicParserPool p = new BasicParserPool();
        p.setIgnoreComments(
            false); }
}
