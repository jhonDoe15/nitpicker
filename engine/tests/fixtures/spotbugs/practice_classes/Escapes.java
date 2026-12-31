public class Escapes {
    Object high() { return new Character('\u0100'); }
    Object dash() { return new Character('\u2013'); }
    Object last() { return new Character('\uffff'); }
    Object low() { return new Character('\u0041'); }
    Object whole() { return new Integer('\u0400'); }
    Object broken() { return new
        Integer(5); }
}
