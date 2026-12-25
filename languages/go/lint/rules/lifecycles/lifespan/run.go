package lifespan

import (
	"go/ast"
	"go/constant"
	"go/types"
	"reflect"
	"slices"
	"strings"

	"github.com/jhonDoe15/nitpicker/languages/go/lint/rules/support"
	"golang.org/x/tools/go/analysis"
)

var waitingPackages = []string{"net", "net/http", "net/rpc", "os/signal"}

var waitingPrefixes = []string{"Listen", "Serve", "Start", "Consume", "Subscribe", "Watch"}

var waitingCalls = []string{"Sleep", "After", "AfterFunc", "Tick", "NewTicker", "NewTimer"}

// lives marks a package of the module that waits for something, itself or through a package it imports.
type lives struct{}

func (*lives) AFact() {}

// WaitsAnalyzer tells whether a package, or one of the module that it imports, may keep its process alive.
var WaitsAnalyzer = &analysis.Analyzer{
	Name:       "module_waits",
	Doc:        "finds the packages of a module that wait for time, signals, the network or other work",
	Requires:   support.Requires,
	ResultType: reflect.TypeFor[bool](),
	FactTypes:  []analysis.Fact{new(lives)},
	Run:        runWaits,
}

func runWaits(pass *analysis.Pass) (any, error) {
	if pass.Module == nil || pass.Module.Path == "" || pass.Module.Version != "" {
		return false, nil
	}
	waits := importsWaiting(pass) || waitsItself(pass)
	if waits {
		pass.ExportPackageFact(new(lives))
	}
	return waits, nil
}

func EndsWithRun(pass *analysis.Pass) bool {
	return pass.Pkg.Name() == "main" && pass.Module != nil && !pass.ResultOf[WaitsAnalyzer].(bool)
}

func importsWaiting(pass *analysis.Pass) bool {
	return slices.ContainsFunc(pass.Pkg.Imports(), func(imported *types.Package) bool {
		if slices.Contains(waitingPackages, imported.Path()) || pass.ImportPackageFact(imported, new(lives)) {
			return true
		}
		return isForeign(pass, imported) && offersWaiting(imported)
	})
}

// isForeign says whether a package comes from another module; the first part of its path is then a host name.
func isForeign(pass *analysis.Pass, pkg *types.Package) bool {
	host, _, _ := strings.Cut(pkg.Path(), "/")
	return strings.Contains(host, ".") && pkg.Path() != pass.Module.Path &&
		!strings.HasPrefix(pkg.Path(), pass.Module.Path+"/")
}

// waitsItself looks for code that keeps a process alive: a wait for time, an empty select, or a loop without an end.
func waitsItself(pass *analysis.Pass) bool {
	kinds := []ast.Node{(*ast.SelectorExpr)(nil), (*ast.SelectStmt)(nil), (*ast.ForStmt)(nil)}
	for cursor := range support.Root(pass).Preorder(kinds...) {
		if !support.InTestFile(pass, cursor.Node()) && waitsAt(pass, cursor.Node()) {
			return true
		}
	}
	return false
}

func waitsAt(pass *analysis.Pass, node ast.Node) bool {
	switch each := node.(type) {
	case *ast.SelectorExpr:
		object := pass.TypesInfo.Uses[each.Sel]
		return object != nil && object.Pkg() != nil && object.Pkg().Path() == "time" &&
			object.Parent() == object.Pkg().Scope() && slices.Contains(waitingCalls, object.Name())
	case *ast.SelectStmt:
		return len(each.Body.List) == 0
	case *ast.ForStmt:
		return holdsAlways(pass, each.Cond) && (pass.Pkg.Name() == "main" || selects(each.Body))
	}
	return false
}

func holdsAlways(pass *analysis.Pass, condition ast.Expr) bool {
	if condition == nil {
		return true
	}
	value := pass.TypesInfo.Types[condition].Value
	return value != nil && value.Kind() == constant.Bool && constant.BoolVal(value)
}

// selects says whether a loop waits for other goroutines, as the loop of a worker does.
func selects(body *ast.BlockStmt) bool {
	return slices.ContainsFunc(body.List, func(statement ast.Stmt) bool {
		_, isSelect := statement.(*ast.SelectStmt)
		return isSelect
	})
}

func offersWaiting(pkg *types.Package) bool {
	scope := pkg.Scope()
	return slices.ContainsFunc(scope.Names(), func(name string) bool {
		switch object := scope.Lookup(name).(type) {
		case *types.Func:
			return isWaiting(object)
		case *types.TypeName:
			named, ok := types.Unalias(object.Type()).(*types.Named)
			if !ok || !object.Exported() {
				return false
			}
			for method := range named.Methods() {
				if isWaiting(method) {
					return true
				}
			}
		}
		return false
	})
}

func isWaiting(function *types.Func) bool {
	return function.Exported() && slices.ContainsFunc(waitingPrefixes, func(prefix string) bool {
		return strings.HasPrefix(function.Name(), prefix)
	})
}
