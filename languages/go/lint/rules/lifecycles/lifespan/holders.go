package lifespan

import (
	"go/types"
	"slices"

	"golang.org/x/tools/go/analysis"
)

type holders struct {
	pkg   *types.Package
	field *types.Var
	seen  map[types.Type]bool
}

func InPackageVariable(pass *analysis.Pass, field *types.Var) bool {
	scope := pass.Pkg.Scope()
	found := &holders{pkg: pass.Pkg, field: field, seen: map[types.Type]bool{}}
	return slices.ContainsFunc(scope.Names(), func(name string) bool {
		variable, ok := scope.Lookup(name).(*types.Var)
		return ok && found.reaches(variable.Type())
	})
}

func (h *holders) reaches(typ types.Type) bool {
	if h.seen[typ] {
		return false
	}
	h.seen[typ] = true
	if named, ok := types.Unalias(typ).(*types.Named); ok && named.Obj().Pkg() != h.pkg && !types.IsInterface(typ) {
		return false
	}
	switch shape := typ.Underlying().(type) {
	case *types.Pointer:
		return h.reaches(shape.Elem())
	case *types.Slice:
		return h.reaches(shape.Elem())
	case *types.Array:
		return h.reaches(shape.Elem())
	case *types.Chan:
		return h.reaches(shape.Elem())
	case *types.Map:
		return h.reaches(shape.Key()) || h.reaches(shape.Elem())
	case *types.Struct:
		for each := range shape.Fields() {
			if each == h.field || h.reaches(each.Type()) {
				return true
			}
		}
	case *types.Interface:
		return h.reachesThrough(shape)
	}
	return false
}

func (h *holders) reachesThrough(face *types.Interface) bool {
	scope := h.pkg.Scope()
	return slices.ContainsFunc(scope.Names(), func(name string) bool {
		object, ok := scope.Lookup(name).(*types.TypeName)
		if !ok || types.IsInterface(object.Type()) {
			return false
		}
		fits := types.Implements(object.Type(), face) || types.Implements(types.NewPointer(object.Type()), face)
		return fits && h.reaches(object.Type())
	})
}
