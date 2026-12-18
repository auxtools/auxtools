use dreammaker::ast::{Block, Expression, Follow, Statement, Term, UnaryOp};

use super::{procs::ProcSource, Compiler};
use crate::diagnostic::Id;
use crate::operands::Variable;
use crate::syntax::{walk_expression, walk_statement, Node as SyntaxNode};
use crate::{Instruction, Node};

pub(super) fn safe_logical_write(compiler: &Compiler, read: &Variable) {
    if compiler.byond.restores_safe_receivers() {
        return;
    }
    let written = match compiler.nodes.last() {
        Some(Node::Instruction(Instruction::SetVar(var) | Instruction::SetVarExpr(var), _)) => var,
        _ => return,
    };
    if matches!(read, Variable::SetCache(..)) && !matches!(written, Variable::SetCache(..)) {
        compiler.warn_bug(
            Id::ByondSafeLogicalWrite,
            "`||=` or `&&=` on a `?.` chain ending in two or more variables (such as `a?.b.c ||= \
             x`): DreamMaker writes through the object read by its test (`a.b.b.c`) or fails on \
             `null`",
            ", whereas dmasm writes `a.b.c`",
        );
    }
}

pub(super) fn check(compiler: &Compiler, source: &ProcSource, code: &Block) {
    let line = source.value.location.line;
    if let Some((id, text)) = proc_warning(compiler, source) {
        compiler.warn_at(id, line, &text);
    }
    let mut walk = Walk {
        compiler,
        loops: vec![],
    };
    walk.block(code, None);
    if compiler.byond.hangs_on_safe_chain_unary() {
        check_safe_chain_unary_hangs(compiler, source, code);
    }
}

fn proc_warning(compiler: &Compiler, source: &ProcSource) -> Option<(Id, String)> {
    let byond = compiler.byond;
    let name = source.name;
    let found = match name {
        "operator<<=" | "operator>>=" if byond.discards_shift_assignment() => (
            Id::ByondShiftAssignDiscarded,
            format!(
                "`{name}`: BYOND discards the result and leaves the variable unchanged, so modify \
             `src` instead"
            ),
        ),
        "operator++" | "operator--" if byond.discards_standalone_increment() => (
            Id::ByondIncrementOperator,
            format!(
                "`{name}`: standalone `a{op}` and `{op}a` statements pass no argument and discard \
                 the result, whereas in `b = a{op}`, `a{op}` passes 1 and assigns the result to \
                 `a`",
                op = &name["operator".len()..]
            ),
        ),
        "operator++" | "operator--" if byond.corrupts_standalone_increment() => (
            Id::ByondIncrementOperator,
            format!(
                "`{name}`: standalone `a{op}` and `{op}a` statements can leave an invalid value in \
                 `a` on 516.1690. Call a named proc instead",
                op = &name["operator".len()..]
            ),
        ),
        "operator++" | "operator--" => (
            Id::ByondIncrementOperator,
            format!(
                "`{name}`: a standalone `a{op}` statement passes no argument, whereas in `b = \
                 a{op}`, `a{op}` passes 1",
                op = &name["operator".len()..]
            ),
        ),
        "operator**" if source.ty.get_proc("operator*").is_some() => (
            Id::ByondPowerCallsMultiply,
            if byond.supports_power_pragma() {
                "`operator**`: `a ** 2` calls `operator*(a)` when both overloads exist unless \
                 `#pragma optimize ** off` precedes the expression"
            } else {
                "`operator**`: `a ** 2` calls `operator*(a)` when both overloads exist"
            }
            .to_owned(),
        ),
        "operator<=>" if byond.find_calls_compare_operator() => (
            Id::ByondCompareOperatorInFind,
            "`operator<=>`: from 516.1674, `list.Find(x)` and `list ^ x` call it for each item, \
             and from 516.1689 they treat a result of 0 as a match"
                .to_owned(),
        ),
        "operator~=" | "operator~!" if byond.discards_equivalence_result() => (
            Id::ByondEquivalenceDiscarded,
            format!(
                "`{name}`: builds 516.1674–516.1688 discard the result and call the opposite \
                 equivalence overload when both exist"
            ),
        ),
        "Uncross" if byond.area_exit_calls_uncross() && source.ty.get().is_subpath_of("/area") => (
            Id::ByondAreaUncross,
            "`Uncross()` on an `/area`: from 516.1683, BYOND calls it and ignores the result, so \
             return 0 from `Exit()` to prevent movement"
                .to_owned(),
        ),
        _ => return None,
    };
    Some(found)
}

#[derive(Clone, Copy, PartialEq)]
enum LoopKind {
    Counted,
    List,
    For,
    While { sole_for_body: bool },
    DoWhile,
}

impl LoopKind {
    const fn is_for(self) -> bool {
        matches!(self, Self::Counted | Self::List | Self::For)
    }
}

fn is_sole_for(block: &Block) -> bool {
    matches!(
        block.as_ref(),
        [stmt]
            if matches!(
                stmt.elem,
                Statement::ForRange(_)
                    | Statement::ForList(_)
                    | Statement::ForKeyValue(_)
                    | Statement::ForInfinite { .. }
                    | Statement::ForLoop { .. }
            )
    )
}

struct Loop {
    kind: LoopKind,
    label: Option<String>,
    try_inside: bool,
}

struct Walk<'c, 'a> {
    compiler: &'c Compiler<'a>,
    loops: Vec<Loop>,
}

impl Walk<'_, '_> {
    fn block(&mut self, block: &Block, label: Option<&str>) {
        let mut label = label.map(str::to_owned);
        for stmt in block.iter() {
            let line = stmt.location.line;
            match &stmt.elem {
                Statement::Label { name, block } => self.block(block, Some(name.as_str())),
                Statement::ForRange(f) => {
                    self.looped(LoopKind::Counted, label.take(), &f.block, line)
                }
                Statement::ForList(f) => self.looped(LoopKind::List, label.take(), &f.block, line),
                Statement::ForKeyValue(f) => {
                    self.looped(LoopKind::List, label.take(), &f.block, line)
                }
                Statement::ForInfinite { block } | Statement::ForLoop { block, .. } => {
                    self.looped(LoopKind::For, label.take(), block, line)
                }
                Statement::While { block, .. } => self.looped(
                    LoopKind::While {
                        sole_for_body: is_sole_for(block),
                    },
                    label.take(),
                    block,
                    line,
                ),
                Statement::DoWhile { block, .. } => {
                    self.looped(LoopKind::DoWhile, label.take(), block, line)
                }
                Statement::If { arms, else_arm } => {
                    for (_, block) in arms.iter() {
                        self.block(block, None);
                    }
                    if let Some(block) = else_arm {
                        self.block(block, None);
                    }
                }
                Statement::Switch { cases, default, .. } => {
                    for (_, block) in cases.iter() {
                        self.block(block, None);
                    }
                    if let Some(block) = default {
                        self.block(block, None);
                    }
                }
                Statement::TryCatch {
                    try_block,
                    catch_block,
                    ..
                } => {
                    let outer = self.loops.last_mut().map(|l| {
                        let was = l.try_inside;
                        l.try_inside = true;
                        was
                    });
                    self.block(try_block, None);
                    if let (Some(was), Some(l)) = (outer, self.loops.last_mut()) {
                        l.try_inside = was;
                    }
                    self.block(catch_block, None);
                }
                Statement::Spawn { block, .. } => {
                    let loops = std::mem::take(&mut self.loops);
                    self.block(block, None);
                    self.loops = loops;
                }
                Statement::Continue(Some(name)) => self.continue_to(name.as_str(), line),
                _ => {}
            }
        }
    }

    fn looped(&mut self, kind: LoopKind, label: Option<String>, block: &Block, line: u32) {
        if self.compiler.byond.has_loop_stack_bugs() && kind == LoopKind::List {
            let caught_outside = self
                .loops
                .iter()
                .rev()
                .scan(false, |seen_try, l| {
                    *seen_try |= l.try_inside;
                    Some((l.kind, *seen_try))
                })
                .any(|(kind, seen_try)| kind == LoopKind::List && seen_try);
            if caught_outside {
                self.compiler.warn_at(
                    Id::ByondListLoopsAcrossTry,
                    line,
                    "nested list loops separated by `try`: catching an inner-loop error makes the \
                     outer loop reuse the inner iterator, which can end the loop early, loop \
                     forever, or crash the world. Use a counted loop or catch inside the inner \
                     loop.",
                );
            }
        }
        self.loops.push(Loop {
            kind,
            label,
            try_inside: false,
        });
        self.block(block, None);
        self.loops.pop();
    }

    fn continue_to(&mut self, name: &str, line: u32) {
        let Some(at) = self
            .loops
            .iter()
            .rposition(|l| l.label.as_deref() == Some(name))
        else {
            return;
        };
        let target = self.loops[at].kind;
        if target.is_for() && self.compiler.byond.rejects_continue_to_for() {
            self.compiler.warn_at(
                Id::ByondLabeledContinueRejected,
                line,
                &format!(
                    "`continue {name}`: DreamMaker 516.1690 rejects a labeled `continue` to a \
                     `for` loop. Use a plain `continue` if this is the innermost loop."
                ),
            );
        } else if let LoopKind::While { sole_for_body } = target {
            if self.compiler.byond.rejects_continue_to_while(sole_for_body) {
                self.compiler.warn_at(
                    Id::ByondLabeledContinueRejected,
                    line,
                    &format!(
                        "`continue {name}`: DreamMaker 516.1690 and later reject a labeled \
                         `continue` to a `while` loop (except when the `while` body is a single \
                         `for` loop from 516.1692). Use a plain `continue` if this is the \
                         innermost loop."
                    ),
                );
            }
        }
        if self.compiler.byond.has_loop_stack_bugs()
            && target == LoopKind::DoWhile
            && self.loops[..at].iter().any(|l| l.kind == LoopKind::Counted)
        {
            self.compiler.warn_at(
                Id::ByondContinueToDoWhile,
                line,
                &format!(
                    "`continue {name}` to a labeled `do` ... `while` inside a counted `for` loop \
                     crashes the world. Use a plain `continue` or a `while` loop."
                ),
            );
        }
    }
}

#[derive(Clone, Copy)]
enum SafeChainUnary {
    Increment,
    Decrement,
    Dereference,
}

fn check_safe_chain_unary_hangs(compiler: &Compiler, source: &ProcSource, code: &Block) {
    let proc_line = source.value.location.line;
    for param in &source.value.parameters {
        let line = line_or(param.location.line, proc_line);
        for expr in param.default.iter().chain(param.in_list.iter()) {
            walk_expression(expr, &mut |node| {
                if let SyntaxNode::Expression(expr) = node {
                    check_base_safe_chain_unary(compiler, expr, line);
                }
            });
        }
    }
    for stmt in code.iter() {
        let line = line_or(stmt.location.line, proc_line);
        walk_statement(&stmt.elem, &mut |node| {
            if let SyntaxNode::Expression(expr) = node {
                check_base_safe_chain_unary(compiler, expr, line);
            }
        });
    }
}

fn check_base_safe_chain_unary(compiler: &Compiler, expr: &Expression, fallback_line: u32) {
    let Expression::Base { term, follow } = expr else {
        return;
    };
    let base_line = line_or(term.location.line, fallback_line);
    let mut safe_chain = matches!(follow.first().map(|f| &f.elem), Some(Follow::Unary(_)))
        && matches!(&term.elem, Term::Expr(inner) if is_bare_safe_chain(inner));
    for f in follow.iter() {
        match &f.elem {
            Follow::Unary(op) => {
                if safe_chain {
                    if let Some(kind) = safe_chain_unary_kind(*op) {
                        warn_safe_chain_unary_hang(
                            compiler,
                            line_or(f.location.line, base_line),
                            kind,
                        );
                    }
                }
                safe_chain = false;
            }
            Follow::ProcReference(_) => {
                safe_chain = false;
            }
            other => {
                if other.is_safe() {
                    safe_chain = true;
                }
            }
        }
    }
}

fn warn_safe_chain_unary_hang(compiler: &Compiler, line: u32, kind: SafeChainUnary) {
    let text = match kind {
        SafeChainUnary::Increment => {
            "`++` on a safe-navigation chain (such as `a?.x++` or `l?[1]++`): DreamMaker 516.1691 \
             hangs while compiling it. Check for `null` and increment without `?.`, `?:`, or \
             `?[`."
        }
        SafeChainUnary::Decrement => {
            "`--` on a safe-navigation chain (such as `a?.x--` or `l?[1]--`): DreamMaker 516.1691 \
             hangs while compiling it. Check for `null` and decrement without `?.`, `?:`, or \
             `?[`."
        }
        SafeChainUnary::Dereference => {
            "`*` on a safe-navigation chain (such as `*a?.v` or `*l?[1]`): DreamMaker 516.1691 \
             hangs while compiling it. Check for `null` and dereference without `?.`, `?:`, or \
             `?[`."
        }
    };
    compiler.warn_at(Id::ByondSafeChainUnaryHang, line, text);
}

fn safe_chain_unary_kind(op: UnaryOp) -> Option<SafeChainUnary> {
    match op {
        UnaryOp::PreIncr | UnaryOp::PostIncr => Some(SafeChainUnary::Increment),
        UnaryOp::PreDecr | UnaryOp::PostDecr => Some(SafeChainUnary::Decrement),
        UnaryOp::Dereference => Some(SafeChainUnary::Dereference),
        UnaryOp::Neg | UnaryOp::Not | UnaryOp::BitNot | UnaryOp::Reference => None,
    }
}

fn strip_parens(mut expr: &Expression) -> &Expression {
    while let Expression::Base { term, follow } = expr {
        if follow.is_empty() {
            if let Term::Expr(inner) = &term.elem {
                expr = inner;
                continue;
            }
        }
        break;
    }
    expr
}

fn is_bare_safe_chain(expr: &Expression) -> bool {
    let Expression::Base { follow, .. } = strip_parens(expr) else {
        return false;
    };
    let mut saw_safe = false;
    for f in follow.iter() {
        if matches!(f.elem, Follow::Unary(_) | Follow::ProcReference(_)) {
            return false;
        }
        if f.elem.is_safe() {
            saw_safe = true;
        }
    }
    saw_safe
}

fn line_or(candidate: u32, fallback: u32) -> u32 {
    if candidate != 0 {
        candidate
    } else {
        fallback
    }
}
