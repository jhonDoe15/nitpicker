package decide

import "go/ast"

func selectsAmongCases(statement *ast.SwitchStmt) bool {
	for _, clause := range statement.Body.List {
		if entry := clause.(*ast.CaseClause); !idle(entry.Body) && !answersYesOrNo(entry.Body) {
			return true
		}
	}
	return false
}

func idle(body []ast.Stmt) bool {
	if len(body) == 0 {
		return true
	}
	statement, ok := body[0].(*ast.ExprStmt)
	if !ok || len(body) != 1 {
		return false
	}
	call, ok := statement.X.(*ast.CallExpr)
	if !ok {
		return false
	}
	name, ok := call.Fun.(*ast.Ident)
	return ok && name.Name == "panic"
}

func answersYesOrNo(body []ast.Stmt) bool {
	if len(body) != 1 {
		return false
	}
	returned, ok := body[0].(*ast.ReturnStmt)
	if !ok || len(returned.Results) != 1 {
		return false
	}
	answer, ok := returned.Results[0].(*ast.Ident)
	return ok && (answer.Name == "true" || answer.Name == "false")
}
