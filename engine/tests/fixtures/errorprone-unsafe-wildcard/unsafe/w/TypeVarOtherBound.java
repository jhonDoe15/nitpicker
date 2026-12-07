package w;
class TypeVarOtherBound<U extends Comparable<U>> { Box<? super U> f; }
