package support

import (
	"go/ast"
	"go/constant"
	"go/token"
	"go/types"
)

func ConstString(info *types.Info, expr ast.Expr) (string, bool) {
	value := info.Types[expr].Value
	if value == nil || value.Kind() != constant.String {
		return "", false
	}
	return constant.StringVal(value), true
}

func IsNil(info *types.Info, expr ast.Expr) bool {
	return info.Types[expr].IsNil()
}

func SumOperands(expr ast.Expr) []ast.Expr {
	if binary, ok := ast.Unparen(expr).(*ast.BinaryExpr); ok && binary.Op == token.ADD {
		return append(SumOperands(binary.X), SumOperands(binary.Y)...)
	}
	return []ast.Expr{expr}
}

func Contains(outer, inner ast.Node) bool {
	return outer.Pos() <= inner.Pos() && inner.End() <= outer.End()
}
