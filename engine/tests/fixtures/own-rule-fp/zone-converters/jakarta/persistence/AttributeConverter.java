package jakarta.persistence;

public interface AttributeConverter<X, Y> {
  Y convertToDatabaseColumn(X attribute);
  X convertToEntityAttribute(Y dbData);
}
