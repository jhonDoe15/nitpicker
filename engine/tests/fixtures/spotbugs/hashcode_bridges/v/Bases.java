package v;

abstract class Base { public boolean equals(Object o) { return o != null; } }

abstract class BaseH { public int hashCode() { return 1; } }

abstract class BaseMid extends Base { }

abstract class BaseMidEq extends Base { public boolean equals(Object o) { return o == null; } }
