import android.os.Parcelable;

class Parcels {
  static class Good implements Parcelable {
    public static final Creator<Good> CREATOR = new Creator<Good>() {
      public Good createFromParcel(Object source) {
        return new Good();
      }

      public Good[] newArray(int size) {
        return new Good[size];
      }
    };
  }

  static class NoCreator implements Parcelable {}

  static class RawCreator implements Parcelable {
    public static final Creator CREATOR = null;
  }

  static class WrongArgument implements Parcelable {
    public static final Creator<String> CREATOR = null;
  }

  static class SuperArgument implements Parcelable {
    public static final Creator<Object> CREATOR = null;
  }

  static class NotStatic implements Parcelable {
    public final Creator<NotStatic> CREATOR = null;
  }

  static class NotPublic implements Parcelable {
    static final Creator<NotPublic> CREATOR = null;
  }

  static class PrivateField implements Parcelable {
    private static final Creator<PrivateField> CREATOR = null;
  }

  static abstract class AbstractNoCreator implements Parcelable {}

  interface Marker extends Parcelable {}

  static class Indirect implements Marker {}

  static class Inherited extends Good implements Parcelable {}

  static class Loader implements Parcelable {
    public static final ClassLoaderCreator<Loader> CREATOR = null;
  }

  interface Mine<T> extends Parcelable.Creator<T> {}

  interface Fixed extends Parcelable.Creator<Sub> {}

  static class Sub implements Parcelable {
    public static final Fixed CREATOR = null;
  }

  static class ViaSubinterface implements Parcelable {
    public static final Mine<ViaSubinterface> CREATOR = null;
  }

  static class ViaWrongSubinterface implements Parcelable {
    public static final Mine<String> CREATOR = null;
  }

  static class OtherNamedField implements Parcelable {
    public static final Creator<OtherNamedField> OTHER = null;
  }

  static class TwoFields implements Parcelable {
    public static final Creator<String> FIRST = null;
    public static final Creator<TwoFields> SECOND = null;
  }

  static class Generic<T> implements Parcelable {
    public static final Creator<Generic<String>> CREATOR = null;
  }

  static class Subclassed extends NoCreator {}

  static class WildcardExtends implements Parcelable {
    public static final Creator<? extends WildcardExtends> CREATOR = null;
  }

  static class WildcardSuper implements Parcelable {
    public static final Creator<? super WildcardSuper> CREATOR = null;
  }

  static class WildcardOther implements Parcelable {
    public static final Creator<? extends String> CREATOR = null;
  }

  static class UnboundedWildcard implements Parcelable {
    public static final Creator<?> CREATOR = null;
  }

  enum Kind implements Parcelable {
    ONE
  }
}
