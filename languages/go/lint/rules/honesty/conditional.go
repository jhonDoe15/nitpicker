package honesty

import (
	"go/ast"

	"github.com/jhonDoe15/nitpicker/languages/go/lint/rules/support"
	"golang.org/x/tools/go/analysis"
)

func Analyzers() []*analysis.Analyzer {
	return []*analysis.Analyzer{
		unassertedAnalyzer, conditionalAnalyzer, reasonAnalyzer, switchedOffAnalyzer, sleepAnalyzer,
	}
}

var conditionalAnalyzer = &analysis.Analyzer{
	Name:     "conditional_assertion_in_test",
	Doc:      "reports an assertion that runs only on some paths of a test",
	Requires: support.Requires,
	Run:      runConditional,
}

const (
	branchMessage = "this assertion runs only when the test takes one path of the `%s` around it, so the test passes " +
		"when the code takes another: check the condition itself first (`if resp == nil { t.Fatal(...) }`), " +
		"then the value, or write one test per case"
	loopMessage = "this assertion is in a loop over a collection that can be empty, so the test can pass without " +
		"checking anything: loop over a literal table with one `t.Run` subtest per case, " +
		"or compare the whole collection at once (`slices.Equal`, `cmp.Diff`)"
)

type walker struct {
	pass   *analysis.Pass
	tables tables
}

func runConditional(pass *analysis.Pass) (any, error) {
	check := walker{pass: pass, tables: tableLiterals(pass)}
	for _, found := range testFiles(pass) {
		for function := range found.judged {
			check.block(function.Body.List, false)
		}
	}
	return nil, nil
}

func (check walker) block(statements []ast.Stmt, later bool) {
	for index, statement := range statements {
		check.statement(statement, later || check.asserts(statements[index+1:]))
	}
}

func (check walker) asserts(statements []ast.Stmt) bool {
	for _, statement := range statements {
		if firstAssertion(check.pass.TypesInfo, statement) != nil {
			return true
		}
	}
	return false
}

func (check walker) statement(statement ast.Stmt, later bool) {
	switch each := statement.(type) {
	case *ast.IfStmt:
		check.ifStatement(each, later)
	case *ast.SwitchStmt:
		check.choice(each, each.Body, "switch", true, later)
	case *ast.TypeSwitchStmt:
		check.choice(each, each.Body, "switch", true, later)
	case *ast.SelectStmt:
		check.choice(each, each.Body, "select", false, later)
	case *ast.ForStmt:
		check.loop(each, each.Body, later)
	case *ast.RangeStmt:
		check.loop(each, each.Body, later)
	case *ast.BlockStmt:
		check.block(each.List, later)
	case *ast.LabeledStmt:
		check.statement(each.Stmt, later)
	default:
		check.literals(statement)
	}
}

func (check walker) literals(node ast.Node) {
	ast.Inspect(node, func(each ast.Node) bool {
		if literal, ok := each.(*ast.FuncLit); ok {
			check.block(literal.Body.List, false)
			return false
		}
		return true
	})
}

func (check walker) ifStatement(statement *ast.IfStmt, later bool) {
	info := check.pass.TypesInfo
	if statement.Init != nil {
		check.literals(statement.Init)
	}
	check.literals(statement.Cond)
	if !check.fails(statement.Body.List) && firstAssertion(info, statement.Body) != nil && !later &&
		firstAssertion(info, statement.Cond) == nil &&
		(statement.Else == nil || firstAssertion(info, statement.Else) == nil) {
		check.pass.Reportf(firstAssertion(info, statement.Body).Pos(), branchMessage, "if")
		return
	}
	check.block(statement.Body.List, later)
	if statement.Else != nil {
		check.statement(statement.Else, later)
	}
}

func (check walker) fails(statements []ast.Stmt) bool {
	for _, statement := range statements {
		expression, ok := statement.(*ast.ExprStmt)
		if !ok {
			continue
		}
		if call, isCall := ast.Unparen(expression.X).(*ast.CallExpr); isCall &&
			testingMethod(check.pass.TypesInfo, call, failures) {
			return true
		}
	}
	return false
}

func (check walker) choice(statement ast.Stmt, body *ast.BlockStmt, kind string, implicit, later bool) {
	info := check.pass.TypesInfo
	guarded, silent, defaulted := false, false, false
	for _, clause := range body.List {
		statements, isDefault := clauseBody(clause)
		asserts := firstAssertion(info, clause) != nil
		guarded = guarded || asserts && !check.fails(statements)
		silent = silent || !asserts
		defaulted = defaulted || isDefault
	}
	silent = silent || implicit && !defaulted
	if guarded && silent && !later {
		check.pass.Reportf(firstAssertion(info, statement).Pos(), branchMessage, kind)
		return
	}
	for _, clause := range body.List {
		statements, _ := clauseBody(clause)
		check.block(statements, later)
	}
}

func clauseBody(clause ast.Stmt) ([]ast.Stmt, bool) {
	switch each := clause.(type) {
	case *ast.CaseClause:
		return each.Body, each.List == nil
	case *ast.CommClause:
		return each.Body, each.Comm == nil
	}
	return nil, false
}

func (check walker) loop(statement ast.Stmt, body *ast.BlockStmt, later bool) {
	info := check.pass.TypesInfo
	if firstAssertion(info, body) == nil || check.alwaysRuns(statement) {
		check.block(body.List, later)
		return
	}
	check.pass.Reportf(firstAssertion(info, body).Pos(), "%s", loopMessage)
}
