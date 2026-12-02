package android.os;

public interface Parcelable {
  interface Creator<T> {
    T createFromParcel(Object source);

    T[] newArray(int size);
  }

  interface ClassLoaderCreator<T> extends Creator<T> {
    T createFromParcel(Object source, ClassLoader loader);
  }
}
