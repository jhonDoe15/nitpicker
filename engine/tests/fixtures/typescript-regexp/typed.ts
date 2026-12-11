const P = RegExp as any;
new P("a{1,1}");
new (RegExp as typeof RegExp)("b{1,1}");
new RegExp("c{1,1}" as string);
new RegExp(<string>"d{1,1}");
new RegExp("e{1,1}"!);
