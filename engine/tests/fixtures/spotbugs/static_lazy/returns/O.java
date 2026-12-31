package returns;
class O { int k; O o2; static O of() { return null; } static O mk() { return new O(); } O touch() { k++; return this; } O self() { return this; } int num() { return k; } }
