// BUG: Diagnostic contains: instantiation of 'T' is mutable, 'T' is a mutable type variable
class ChildGenericWithImmutableParam<T> extends GenericWithImmutableParam<T> {}
