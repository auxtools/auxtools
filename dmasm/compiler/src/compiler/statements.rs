use dreammaker::ast::{
    AssignOp, Block, CatchVar, Expression, Follow, ForListVar, Ident, ListAccessKind,
    PropertyAccessKind, Spanned, Statement, Term, UnaryOp, VarStatement,
};

use super::chain_builder::Field;
use super::procs::{LoopLabels, ProcSource};
use super::{CompileError, Compiler, EvalKind};
use crate::diagnostic::Id;
use crate::operands::{Label, Value, Variable};
use crate::{ByondVersion, Instruction, Node};

pub(super) fn emit_proc_body(
    compiler: &mut Compiler,
    source: &ProcSource,
    code: &Block,
) -> Result<(), CompileError> {
    let first_statement = code.first().map(|stmt| stmt.location.line);
    let first_line = source
        .value
        .first_line
        .or(first_statement)
        .unwrap_or(source.value.location.line + 1);

    compiler.emit_ins(Instruction::DbgLine(first_line));
    super::known_bugs::check(compiler, source, code);
    let mut scan = LabelScan::default();
    label_iterators(code, 0, &mut scan);
    for (name, depth) in scan.bare {
        if scan.gotos.contains(&name) && !scan.labels.contains_key(&name) {
            scan.labels.insert(name.clone(), depth);
            ctx(compiler).bare_labels.insert(name);
        }
    }
    ctx(compiler).label_iterators = scan.labels;

    ctx(compiler)
        .later_statics
        .push(super::procs::LaterStatics::of_block(code));
    let params = source
        .value
        .parameters
        .iter()
        .filter(|p| !p.absolute && p.name.as_str() != "...");
    for (index, param) in params.enumerate() {
        let Some(default) = &param.default else {
            continue;
        };
        let arg = Variable::Arg(index as u32);
        let skip = compiler.new_label();
        compiler.emit_ins(Instruction::GetVar(arg.clone()));
        compiler.emit_ins(Instruction::IsNull);
        compiler.emit_ins(Instruction::Test);
        compiler.emit_ins(Instruction::Jz(Label::Named(skip.clone())));
        compiler.emit_ins(Instruction::DbgLine(param.location.line));
        if path_division(default) {
            compiler.warn_bug(
                crate::diagnostic::Id::ByondDefaultDivisionDropped,
                &format!(
                    "default for parameter `{}` divides a variable by a number: without spaces \
                     (`a.b/10`), DreamMaker parses it as a path and drops the division",
                    param.name
                ),
                ", whereas dmasm performs the division",
            );
        }
        let default = match default {
            Expression::BinaryOp {
                op: dreammaker::ast::BinaryOp::In,
                lhs,
                ..
            } => &**lhs,
            other => other,
        };
        compiler.implicit_type = implied_for(
            compiler,
            &param.var_type.type_path.to_string(),
            param.name.as_str(),
        );
        let kind = compiler.emit_expr(default.clone());
        compiler.implicit_type = None;
        let kind = kind?;
        compiler.emit_move_to_stack(kind)?;
        compiler.emit_ins(Instruction::SetVar(arg));
        compiler.emit_label(skip);
    }
    ctx(compiler).later_statics.pop();

    let return_type = source
        .ty
        .get()
        .procs
        .get(source.name)
        .and_then(|p| p.declaration.as_ref())
        .is_some_and(|d| d.location == source.value.location && !d.return_type.is_empty());
    if return_type {
        compiler.emit_ins(Instruction::DbgLine(source.value.location.line));
    }

    let assigns = assignment_operator(source.name);
    if assigns {
        if !return_type {
            compiler.emit_ins(Instruction::DbgLine(first_line));
        }
        compiler.emit_ins(Instruction::DbgLine(source.value.location.line));
        compiler.emit_ins(Instruction::GetVar(Variable::Src));
        compiler.emit_ins(Instruction::SetVar(Variable::Dot));
    }

    let has_defaults = source.value.parameters.iter().any(|p| p.default.is_some());
    let skip_first_line =
        !has_defaults && !return_type && !assigns && first_statement == Some(first_line);
    emit_block_inner(compiler, code, skip_first_line)
}

fn assignment_operator(name: &str) -> bool {
    matches!(
        name,
        "operator+="
            | "operator-="
            | "operator*="
            | "operator/="
            | "operator%="
            | "operator%%="
            | "operator&="
            | "operator|="
            | "operator^="
            | "operator<<="
            | "operator>>="
            | "operator:="
            | "operator++"
            | "operator--"
    )
}

fn emit_block(compiler: &mut Compiler, block: &Block) -> Result<(), CompileError> {
    emit_block_inner(compiler, block, false)
}

#[derive(Default)]
struct LabelScan {
    labels: std::collections::HashMap<String, u32>,
    bare: std::collections::HashMap<String, u32>,
    gotos: std::collections::HashSet<String>,
}

fn label_iterators(block: &[Spanned<Statement>], depth: u32, out: &mut LabelScan) {
    for stmt in block.iter() {
        match &stmt.elem {
            Statement::Label { name, block } => {
                out.labels.insert(name.as_str().to_owned(), depth);
                label_iterators(block, depth, out);
            }
            Statement::ForList(f) => {
                let counts = !matches!(
                    &f.in_list,
                    Some(Expression::BinaryOp {
                        op: dreammaker::ast::BinaryOp::To,
                        ..
                    })
                );
                label_iterators(&f.block, depth + counts as u32, out);
            }
            Statement::ForKeyValue(f) => label_iterators(&f.block, depth + 1, out),
            Statement::ForRange(f) => label_iterators(&f.block, depth, out),
            Statement::ForLoop { block, .. }
            | Statement::ForInfinite { block }
            | Statement::While { block, .. }
            | Statement::DoWhile { block, .. } => label_iterators(block, depth, out),
            Statement::If { arms, else_arm } => {
                for (_, block) in arms.iter() {
                    label_iterators(block, depth, out);
                }
                if let Some(block) = else_arm {
                    label_iterators(block, depth, out);
                }
            }
            Statement::Switch { cases, default, .. } => {
                for (_, block) in cases.iter() {
                    label_iterators(block, depth, out);
                }
                if let Some(block) = default {
                    label_iterators(block, depth, out);
                }
            }
            Statement::TryCatch {
                try_block,
                catch_block,
                ..
            } => {
                label_iterators(try_block, depth, out);
                label_iterators(catch_block, depth, out);
            }
            Statement::Spawn { block, .. } => label_iterators(block, depth, out),
            Statement::Goto(name) => {
                out.gotos.insert(name.as_str().to_owned());
            }
            Statement::Expr(expr) => {
                if let Some(name) = bare_name(expr) {
                    out.bare.entry(name.to_owned()).or_insert(depth);
                }
            }
            _ => {}
        }
    }
}

pub(super) fn is_bare_label(block: &[Spanned<Statement>], expr: &Expression) -> bool {
    let Some(name) = bare_name(expr) else {
        return false;
    };
    let mut scan = LabelScan::default();
    label_iterators(block, 0, &mut scan);
    scan.gotos.contains(name) && !scan.labels.contains_key(name)
}

fn bare_name(expr: &Expression) -> Option<&str> {
    match expr {
        Expression::Base { term, follow } if follow.is_empty() => match &term.elem {
            Term::Ident(name) => Some(name.as_str()),
            _ => None,
        },
        _ => None,
    }
}

fn emit_block_inner(
    compiler: &mut Compiler,
    block: &Block,
    skip_first_line: bool,
) -> Result<(), CompileError> {
    compiler.proc.scopes.push(vec![]);
    compiler
        .proc
        .later_statics
        .push(super::procs::LaterStatics::of_block(block));
    let scope = compiler.proc.scopes.len() - 1;
    compiler.proc.block_locals.push((scope, declared_in(block)));
    let mut skip_next = false;
    for (i, stmt) in block.iter().enumerate() {
        if let Some(later) = compiler.proc.later_statics.last_mut() {
            later.at = Some((i, 0));
        }
        if skip_next {
            skip_next = false;
            continue;
        }
        let line = stmt.location.line;
        compiler.read_to = None;
        let next_line = {
            let ctx = ctx(compiler);
            let found = ctx
                .next_lines
                .binary_search_by_key(&stmt.location, |(at, _)| *at);
            ctx.next_line = found.ok().map(|i| ctx.next_lines[i].1);
            ctx.next_line
        };
        match &stmt.elem {
            Statement::Expr(expr)
                if compiler.read_on_line(expr).is_some_and(|l| l > line)
                    && matches!(
                        expr,
                        Expression::BinaryOp { .. } | Expression::TernaryOp { .. }
                    ) => {}
            Statement::Return(Some(value)) => match after_leading_text(value, next_line) {
                Some(after) => {
                    compiler.emit_ins(Instruction::DbgLine(after));
                    compiler.emit_ins(Instruction::DbgLine(line));
                    compiler.skip_compound = true;
                }
                None if !(skip_first_line && i == 0) => {
                    compiler.emit_ins(Instruction::DbgLine(line))
                }
                None => {}
            },
            _ if !(skip_first_line && i == 0) => compiler.emit_ins(Instruction::DbgLine(line)),
            _ => {}
        }
        if let Statement::Spawn { delay, block: body } = &stmt.elem {
            if body.is_empty() && i + 1 < block.len() {
                let next = Statement::Spawn {
                    delay: delay.clone(),
                    block: block[i + 1..i + 2].to_vec().into(),
                };
                emit_statement(compiler, &next, stmt.location.line).map_err(|e| match e {
                    CompileError::AtLine(..) => e,
                    e => CompileError::AtLine(stmt.location.line, Box::new(e)),
                })?;
                skip_next = true;
                continue;
            }
        }
        emit_statement(compiler, &stmt.elem, stmt.location.line).map_err(|e| match e {
            CompileError::AtLine(..) => e,
            e => CompileError::AtLine(stmt.location.line, Box::new(e)),
        })?;
    }
    compiler.proc.scopes.pop();
    compiler.proc.later_statics.pop();
    compiler.proc.block_locals.pop();
    Ok(())
}

fn declared_in(block: &Block) -> std::collections::HashSet<String> {
    let mut names = std::collections::HashSet::new();
    for statement in block.iter() {
        match &statement.elem {
            Statement::Var(var) => {
                names.insert(var.name.to_string());
            }
            Statement::Vars(vars) => names.extend(vars.iter().map(|var| var.name.to_string())),
            Statement::TryCatch { catch_params, .. } => {
                for var in crate::syntax::catch_declarations(catch_params) {
                    names.insert(var.name.to_string());
                }
            }
            _ => {}
        }
    }
    names
}

fn ctx<'c, 'a>(compiler: &'c mut Compiler<'a>) -> &'c mut super::procs::ProcCtx<'a> {
    &mut compiler.proc
}

fn emit_value(compiler: &mut Compiler, expr: &Expression) -> Result<(), CompileError> {
    let kind = compiler.emit_expr(expr.clone())?;
    compiler.emit_move_to_stack(kind)?;
    Ok(())
}

fn condition_end(compiler: &mut Compiler, condition: &Spanned<Expression>) {
    if let Some(end) = super::line_at(ctx(compiler).end_lines, condition.location) {
        compiler.read_on(end);
    }
}

fn emit_condition_jz(
    compiler: &mut Compiler,
    expr: &Expression,
    target: &str,
) -> Result<(), CompileError> {
    emit_condition(compiler, expr)?;
    compiler.emit_ins(Instruction::Jz(Label::Named(target.to_owned())));
    Ok(())
}

fn emit_condition(compiler: &mut Compiler, expr: &Expression) -> Result<(), CompileError> {
    compiler.condition_chain = matches!(
        expr,
        Expression::BinaryOp {
            op: dreammaker::ast::BinaryOp::And | dreammaker::ast::BinaryOp::Or,
            ..
        }
    );
    let kind = compiler.emit_expr_or_flag(expr.clone())?;
    compiler.condition_chain = false;
    if !super::fold::is_logic(expr) && matches!(kind, EvalKind::Flag { .. }) {
        return Ok(());
    }
    compiler.emit_move_to_stack(kind)?;
    compiler.emit_ins(Instruction::Test);
    Ok(())
}

fn emit_statement(
    compiler: &mut Compiler,
    stmt: &Statement,
    line: u32,
) -> Result<(), CompileError> {
    if let Statement::Expr(expr) = stmt {
        if let Some(name) = bare_name(expr) {
            if ctx(compiler).bare_labels.remove(name) {
                ctx(compiler).clear_new_vars = true;
                compiler.emit_label(format!("USER_{}", name));
                return Ok(());
            }
        }
    }
    if matches!(
        stmt,
        Statement::ForLoop { .. }
            | Statement::ForList(_)
            | Statement::ForRange(_)
            | Statement::ForKeyValue(_)
            | Statement::Label { .. }
    ) {
        ctx(compiler).clear_new_vars = true;
    }
    let is_loop = matches!(
        stmt,
        Statement::ForLoop { .. }
            | Statement::ForInfinite { .. }
            | Statement::ForList(_)
            | Statement::ForRange(_)
            | Statement::ForKeyValue(_)
            | Statement::While { .. }
            | Statement::DoWhile { .. }
    );
    if is_loop {
        let res = emit_statement_inner(compiler, stmt, line);
        compiler.cache = None;
        return res;
    }
    emit_statement_inner(compiler, stmt, line)
}

fn emit_statement_inner(
    compiler: &mut Compiler,
    stmt: &Statement,
    line: u32,
) -> Result<(), CompileError> {
    if matches!(
        stmt,
        Statement::ForLoop { .. }
            | Statement::ForInfinite { .. }
            | Statement::ForList(_)
            | Statement::ForRange(_)
            | Statement::ForKeyValue(_)
    ) {
        compiler.cache = None;
    }
    match stmt {
        Statement::Expr(expr) => emit_expr_statement(compiler, expr),

        Statement::Return(value) => {
            let is_dot = |e: &Expression| {
                matches!(strip_parens(e), Expression::Base { term, follow }
                if follow.is_empty() && matches!(&term.elem, Term::Ident(i) if i.as_str() == "."))
            };
            match value {
                Some(expr) if is_dot(expr) => compiler.emit_ins(Instruction::End),
                Some(expr) => {
                    compiler.regroup_root = true;
                    emit_value(compiler, expr)?;
                    compiler.emit_ins(Instruction::Ret);
                }
                None => compiler.emit_ins(Instruction::End),
            }
            Ok(())
        }

        Statement::If { arms, else_arm }
            if arms
                .iter()
                .any(|(c, _)| super::fold::value(compiler, &c.elem).is_some()) =>
        {
            let mut live: Vec<(Spanned<Expression>, Block)> = vec![];
            let mut else_block = else_arm.clone();
            let mut dropped_after = false;
            for (cond, block) in arms.iter() {
                match super::fold::value(compiler, &cond.elem) {
                    Some(c) if !c.truthy() => dropped_after = !live.is_empty(),
                    Some(_) => {
                        else_block = Some(block.clone());
                        break;
                    }
                    None => {
                        live.push((cond.clone(), block.clone()));
                        dropped_after = false;
                    }
                }
            }
            if dropped_after && else_block.is_none() {
                else_block = Some(Default::default());
            }
            if live.is_empty() {
                compiler.cache = None;
                if let Some(block) = &else_block {
                    emit_block(compiler, block)?;
                    compiler.cache = None;
                }
                return Ok(());
            }
            emit_statement(
                compiler,
                &Statement::If {
                    arms: live,
                    else_arm: else_block,
                },
                line,
            )
        }

        Statement::If { arms, else_arm } => {
            let end = compiler.new_label();
            let count = arms.len();
            for (i, (condition, block)) in arms.iter().enumerate() {
                if i > 0 {
                    compiler.emit_ins(Instruction::DbgLine(condition.location.line));
                }
                let next = compiler.new_label();
                condition_end(compiler, condition);
                emit_condition_jz(compiler, &condition.elem, &next)?;
                emit_block(compiler, block)?;
                let last = i + 1 == count && else_arm.is_none();
                if !last {
                    compiler.emit_ins(Instruction::Jmp(Label::Named(end.clone())));
                }
                compiler.emit_label(next);
            }
            if let Some(block) = else_arm {
                emit_block(compiler, block)?;
            }
            compiler.emit_label(end);
            Ok(())
        }

        Statement::While { condition, block } => {
            if super::fold::value(compiler, &condition.elem).is_some_and(|c| !c.truthy()) {
                return Ok(());
            }
            let head = compiler.new_label();
            let end = compiler.new_label();
            compiler.emit_loop_label(head.clone());
            if super::fold::value(compiler, &condition.elem).is_none_or(|c| !c.truthy()) {
                condition_end(compiler, condition);
                emit_condition_jz(compiler, &condition.elem, &end)?;
            }
            emit_loop_body(compiler, block, &head, &end)?;
            compiler.emit_ins(Instruction::JmpLoop(Label::Named(head)));
            compiler.emit_label(end);
            Ok(())
        }

        Statement::DoWhile { block, condition } => {
            let head = compiler.new_label();
            let cont = compiler.new_label();
            let end = compiler.new_label();
            compiler.emit_loop_label(head.clone());
            emit_loop_body(compiler, block, &cont, &end)?;
            compiler.emit_label(cont);
            match super::fold::value(compiler, &condition.elem).map(|c| c.truthy()) {
                Some(false) => {}
                Some(_) => compiler.emit_ins(Instruction::JmpLoop(Label::Named(head))),
                None => {
                    compiler.emit_ins(Instruction::DbgLine(condition.location.line));
                    emit_condition(compiler, &condition.elem)?;
                    compiler.emit_ins(Instruction::JnzLoop(Label::Named(head)));
                }
            }
            compiler.emit_label(end);
            Ok(())
        }

        Statement::ForLoop {
            init,
            test,
            inc,
            block,
        } => {
            ctx(compiler).scopes.push(vec![]);
            if let Some(init) = init {
                emit_for_init(compiler, init, line)?;
            }
            let head = compiler.new_label();
            let cont = compiler.new_label();
            let end = compiler.new_label();
            compiler.emit_loop_label(head.clone());
            if let Some(test) = test {
                emit_condition_jz(compiler, test, &end)?;
            }
            emit_loop_body(compiler, block, &cont, &end)?;
            compiler.emit_label(cont);
            if let Some(inc) = inc {
                compiler.emit_ins(Instruction::DbgLine(line));
                emit_statement(compiler, inc, line)?;
            }
            compiler.emit_ins(Instruction::JmpLoop(Label::Named(head)));
            compiler.emit_label(end);
            ctx(compiler).scopes.pop();
            Ok(())
        }

        Statement::ForList(for_list) => {
            if let Some(Expression::BinaryOp {
                op: dreammaker::ast::BinaryOp::To,
                lhs,
                rhs,
            }) = &for_list.in_list
            {
                let range = dreammaker::ast::ForRangeStatement {
                    keyword: dreammaker::ast::RangeKeyword::In,
                    var_type: for_list.var_type.clone(),
                    var: for_list.var.clone(),
                    input_type: for_list.input_type,
                    start: (**lhs).clone(),
                    end: (**rhs).clone(),
                    step: None,
                    block: for_list.block.clone(),
                };
                return emit_statement(compiler, &Statement::ForRange(Box::new(range)), line);
            }
            ctx(compiler).scopes.push(vec![]);
            declare_place_root(compiler, &for_list.var, &for_list.var_type)?;
            if let ForListVar::Place(place) = &for_list.var {
                if for_list.in_list.is_none()
                    && for_list.input_type.is_none()
                    && !is_var_chain(&unparenthesised(place))
                {
                    ctx(compiler).scopes.pop();
                    return Ok(());
                }
            }
            let (var, declared) = match (&for_list.var, &for_list.var_type) {
                (ForListVar::Name(name), Some(var_type)) => {
                    let ty = var_type.type_path.to_string();
                    refuse_visible_name(compiler, name.as_str())?;
                    let slot = ctx(compiler).declare_typed_local(name.as_str(), ty.clone());
                    compiler.emit_ins(Instruction::PushVal(Value::Null));
                    compiler.emit_ins(Instruction::SetVar(Variable::Local(slot)));
                    (
                        LoopVar::Var(EvalKind::Var(Variable::Local(slot))),
                        LoopType::declared(ty),
                    )
                }
                (ForListVar::Name(name), None) => {
                    let name_expr = Expression::from(Term::Ident(name.clone()));
                    let ty = loop_type(compiler, &name_expr);
                    (LoopVar::Var(compiler.emit_find_var(name.clone())?), ty)
                }
                (ForListVar::Place(place), _) => {
                    let place = unparenthesised(place);
                    refuse_dereferenced_proc_call(compiler, &place)?;
                    let ty = loop_type(compiler, &place);
                    (LoopVar::Place(place), ty)
                }
            };
            let var = match var {
                LoopVar::Var(kind) => LoopVar::Var(lvalue_var(compiler, kind)?),
                LoopVar::Place(place) => LoopVar::Place(place),
            };
            compiler.cache = None;
            let kind = match &for_list.in_list {
                Some(list) => match iterator_kind(list) {
                    Some((kind, args)) => {
                        for arg in args.iter() {
                            emit_value(compiler, arg)?;
                        }
                        let wanted = if kind == 19 { 6 } else { 2 };
                        for _ in args.len().min(wanted)..wanted {
                            compiler.emit_ins(Instruction::PushVal(Value::Null));
                        }
                        kind
                    }
                    None => {
                        emit_value(compiler, list)?;
                        5
                    }
                },
                None => {
                    compiler.emit_ins(Instruction::GetVar(Variable::World));
                    5
                }
            };
            let nested = ctx(compiler).iterators > 0;
            let input = for_list.input_type.filter(|i| !i.is_empty()).or_else(|| {
                for_list
                    .var_type
                    .as_ref()
                    .map(|v| v.input_type)
                    .filter(|i| !i.is_empty())
            });
            let (mut filter, mut check) = match input {
                Some(input) => (crate::TypeFilter::from_bits_truncate(input.bits()), None),
                _ => loop_filter(compiler, &declared.path),
            };
            if for_list.in_list.is_none()
                && input.is_none()
                && (filter.is_empty() || is_list_path(&declared.path))
                && !declared.checked_in_world_loop
            {
                if let Some(path) = check.take() {
                    compiler.emit_ins(Instruction::PushVal(Value::Path(path)));
                    filter = crate::TypeFilter::DATUM_INSTANCES;
                }
            }
            if nested {
                compiler.emit_ins(Instruction::IterPush);
            }
            compiler.emit_ins(Instruction::IterLoad(kind, filter));
            let head = compiler.new_label();
            let end = compiler.new_label();
            compiler.emit_loop_label(head.clone());
            compiler.emit_ins(Instruction::IterNext);
            match &var {
                LoopVar::Var(var) => compiler.emit_ins(Instruction::SetVar(var.clone())),
                LoopVar::Place(place) => emit_store(compiler, place)?,
            }
            compiler.emit_ins(Instruction::Jz(Label::Named(end.clone())));
            if let Some(path) = check {
                match var {
                    LoopVar::Var(var) => compiler.emit_ins(Instruction::GetVar(var)),
                    LoopVar::Place(place) => {
                        emit_value(compiler, &place)?;
                    }
                }
                compiler.emit_ins(Instruction::PushVal(Value::Path(path)));
                compiler.emit_ins(Instruction::IsType);
                compiler.emit_ins(Instruction::Test);
                compiler.emit_ins(Instruction::JzLoop(Label::Named(head.clone())));
            }
            ctx(compiler).iterators += 1;
            if nested {
                ctx(compiler).cleanups.push(Instruction::IterPop);
            }
            emit_loop_body(compiler, &for_list.block, &head, &end)?;
            ctx(compiler).iterators -= 1;
            if nested {
                ctx(compiler).cleanups.pop();
            }
            compiler.emit_ins(Instruction::JmpLoop(Label::Named(head)));
            compiler.emit_label(end);
            if nested {
                compiler.emit_ins(Instruction::IterPop);
            }
            ctx(compiler).scopes.pop();
            Ok(())
        }

        Statement::ForRange(for_range) => {
            if let ForListVar::Place(place) = &for_range.var {
                let safe = matches!(
                    unparenthesised(place),
                    Expression::Base { follow, .. } if follow.iter().any(|f| is_safe_follow(&f.elem))
                );
                if safe && for_range.keyword == dreammaker::ast::RangeKeyword::Assign {
                    compiler.warn_bug(
                        Id::ByondRangeLoopOmitted,
                        SAFE_RANGE_ASSIGN_BUG,
                        OMITTED_TOO,
                    );
                    return Ok(());
                }
            }
            ctx(compiler).scopes.push(vec![]);
            declare_place_root(compiler, &for_range.var, &for_range.var_type)?;
            if let Some(Expression::AssignOp { .. }) = &for_range.step {
                if let (ForListVar::Name(name), Some(var_type)) =
                    (&for_range.var, &for_range.var_type)
                {
                    refuse_visible_name(compiler, name.as_str())?;
                    let slot = ctx(compiler)
                        .declare_typed_local(name.as_str(), var_type.type_path.to_string());
                    compiler.emit_ins(Instruction::PushVal(Value::Null));
                    compiler.emit_ins(Instruction::SetVar(Variable::Local(slot)));
                }
                compiler.warn_bug(Id::ByondRangeLoopOmitted, STEP_ASSIGNMENT_BUG, OMITTED_TOO);
                ctx(compiler).scopes.pop();
                return Ok(());
            }
            let (var, declared) = match (&for_range.var, &for_range.var_type) {
                (ForListVar::Name(name), Some(var_type)) => {
                    let ty = var_type.type_path.to_string();
                    refuse_visible_name(compiler, name.as_str())?;
                    let slot = ctx(compiler).declare_typed_local(name.as_str(), ty.clone());
                    compiler.emit_ins(Instruction::PushVal(Value::Null));
                    compiler.emit_ins(Instruction::SetVar(Variable::Local(slot)));
                    (
                        StoredPlace::plain(Variable::Local(slot)),
                        LoopType::declared(ty),
                    )
                }
                (ForListVar::Name(name), None) => {
                    let ty = loop_type(compiler, &Expression::from(Term::Ident(name.clone())));
                    let var = compiler.emit_find_var(name.clone())?;
                    (StoredPlace::plain(lvalue_var(compiler, var)?), ty)
                }
                (ForListVar::Place(place), _)
                    if safe_receiver_follows(&unparenthesised(place)).is_some() =>
                {
                    let place = unparenthesised(place);
                    let ty = loop_type(compiler, &place);
                    (safe_place_var_without_its_code(compiler, &place)?, ty)
                }
                (ForListVar::Place(place), _) => {
                    let place = unparenthesised(place);
                    refuse_dereferenced_call(compiler, &place)?;
                    let ty = loop_type(compiler, &place);
                    let stored = match place_var_without_its_code(compiler, &place, false) {
                        Err(CompileError::ExpectedLValue) if ends_in_scoped_variable(&place) => {
                            place_var_without_its_code(compiler, &place, true)?
                        }
                        stored => stored?,
                    };
                    (stored, ty)
                }
            };
            let typed = for_range.input_type.is_some_and(|i| !i.is_empty())
                || for_range
                    .var_type
                    .as_ref()
                    .is_some_and(|v| !v.input_type.is_empty());
            let check = match typed {
                true => None,
                false => loop_filter(compiler, &declared.path).1,
            };
            emit_value(compiler, &for_range.start)?;
            emit_value(compiler, &for_range.end)?;
            let head = compiler.new_label();
            let end = compiler.new_label();
            let step = match &for_range.step {
                Some(step) => Some(step_as_dreammaker_reads_it(compiler, step)?),
                None => None,
            };
            let step = step.as_ref().filter(|step| {
                super::fold::value(compiler, step) != Some(super::fold::Constant::Number(1.0))
            });
            let exit = Label::Named(end.clone());
            let (store, cached_as) = match step {
                Some(step) => {
                    emit_value(compiler, step)?;
                    compiler.emit_ins(Instruction::Check3Numbers);
                    (
                        Instruction::ForRangeStep(exit.clone(), var.var.clone()),
                        Instruction::ForRangeStep(exit, var.cached_as),
                    )
                }
                None => {
                    compiler.emit_ins(Instruction::Check2Numbers);
                    (
                        Instruction::ForRange(exit.clone(), var.var.clone()),
                        Instruction::ForRange(exit, var.cached_as),
                    )
                }
            };
            compiler.emit_loop_label(head.clone());
            emit_store_to(compiler, store, cached_as, var.explicit_src);
            compiler.end_assignment_statement();
            if let Some(path) = check {
                match &for_range.var {
                    ForListVar::Place(place) => emit_value(compiler, &unparenthesised(place))?,
                    ForListVar::Name(_) => compiler.emit_ins(Instruction::GetVar(var.var)),
                }
                compiler.emit_ins(Instruction::PushVal(Value::Path(path)));
                compiler.emit_ins(Instruction::IsType);
                compiler.emit_ins(Instruction::Test);
                compiler.emit_ins(Instruction::JzLoop(Label::Named(head.clone())));
            }
            let n = if step.is_some() { 3 } else { 2 };
            ctx(compiler).cleanups.push(Instruction::PopN(n));
            let res = emit_loop_body(compiler, &for_range.block, &head, &end);
            ctx(compiler).cleanups.pop();
            res?;
            compiler.emit_ins(Instruction::JmpLoop(Label::Named(head)));
            compiler.emit_label(end);
            compiler.emit_ins(Instruction::PopN(n));
            ctx(compiler).scopes.pop();
            Ok(())
        }

        Statement::Var(var) => {
            let next_line = ctx(compiler).next_line;
            text_read_ahead(compiler, var, next_line);
            emit_var_statement_then(compiler, var, false)
        }
        Statement::Vars(vars) => {
            let next_line = ctx(compiler).next_line;
            for (i, var) in vars.iter().enumerate() {
                if let Some((at, _)) = ctx(compiler).later_statics.last().and_then(|l| l.at) {
                    let later = ctx(compiler).later_statics.last_mut();
                    later.expect("a block").at = Some((at, i));
                }
                let next = if i + 1 == vars.len() {
                    next_line
                } else {
                    Some(line)
                };
                text_read_ahead(compiler, var, next);
                emit_var_statement_then(compiler, var, false)?;
            }
            Ok(())
        }

        Statement::Switch {
            input,
            cases,
            default,
        } => {
            emit_value(compiler, input)?;
            let end = compiler.new_label();
            let default_label = if default.is_some() {
                compiler.new_label()
            } else {
                end.clone()
            };
            let mut exact = vec![];
            let mut ranges = vec![];
            let mut arm_labels = vec![];
            for (values, _) in cases.iter() {
                let label = compiler.new_label();
                for case in values.elem.iter().rev() {
                    match case {
                        dreammaker::ast::Case::Exact(e) => {
                            exact.push((constant_value(compiler, e)?, Label::Named(label.clone())))
                        }
                        dreammaker::ast::Case::Range(a, b) => ranges.push((
                            constant_value(compiler, a)?,
                            constant_value(compiler, b)?,
                            Label::Named(label.clone()),
                        )),
                    }
                }
                arm_labels.push(label);
            }
            if ranges.is_empty() {
                compiler.emit_ins(Instruction::Switch(crate::SwitchParams {
                    default: Label::Named(default_label.clone()),
                    cases: exact,
                }));
            } else {
                compiler.emit_ins(Instruction::SwitchRange(crate::SwitchRangeParams {
                    default: Label::Named(default_label.clone()),
                    cases: exact,
                    range_cases: ranges,
                }));
            }
            let count = cases.len();
            for (i, ((_, block), label)) in cases.iter().zip(arm_labels).enumerate() {
                compiler.emit_label(label);
                emit_block(compiler, block)?;
                if i + 1 < count || default.is_some() {
                    compiler.emit_ins(Instruction::Jmp(Label::Named(end.clone())));
                }
            }
            if let Some(block) = default {
                compiler.emit_label(default_label);
                emit_block(compiler, block)?;
            }
            compiler.emit_label(end);
            Ok(())
        }

        Statement::Setting { .. } => Ok(()),

        Statement::Break(label) | Statement::Continue(label) => {
            let target = find_loop(compiler, label.as_ref().map(|l| l.as_str()))?;
            let live = if matches!(stmt, Statement::Break(_)) {
                target.break_cleanups
            } else {
                target.cleanups
            };
            let cleanups: Vec<Instruction> = ctx(compiler).cleanups[live..]
                .iter()
                .rev()
                .cloned()
                .collect();
            for ins in cleanups {
                compiler.emit_ins(ins);
            }
            let in_try = ctx(compiler).try_depth > 0;
            compiler.emit_ins(match (matches!(stmt, Statement::Break(_)), in_try) {
                (true, false) => Instruction::Jmp(Label::Named(target.break_label)),
                (true, true) => Instruction::Catch(Label::Named(target.break_label)),
                (false, false) => Instruction::JmpLoop(Label::Named(target.continue_label)),
                (false, true) => Instruction::TryJmp(Label::Named(target.continue_label)),
            });
            Ok(())
        }

        Statement::Spawn { delay, block } => {
            match delay {
                Some(delay) => emit_value(compiler, delay)?,
                None => compiler.emit_ins(Instruction::PushInt(0)),
            }
            let after = compiler.new_label();
            compiler.emit_ins(Instruction::Spawn(Label::Named(after.clone())));
            let res = emit_block(compiler, block);
            res?;
            compiler.emit_ins(Instruction::End);
            compiler.emit_label(after);
            Ok(())
        }

        Statement::Throw(expr) => {
            emit_value(compiler, expr)?;
            compiler.emit_ins(Instruction::Throw);
            Ok(())
        }

        Statement::TryCatch {
            try_block,
            catch_params,
            catch_block,
        } => {
            let catch = compiler.new_label();
            let end = compiler.new_label();
            compiler.emit_ins(Instruction::Try(Label::Named(catch.clone())));
            ctx(compiler).try_depth += 1;
            let res = emit_block(compiler, try_block);
            ctx(compiler).try_depth -= 1;
            res?;
            compiler.emit_ins(Instruction::Catch(Label::Named(end.clone())));
            compiler.emit_label(catch);
            match &catch_params[..] {
                [] => compiler.emit_ins(Instruction::Pop),
                [param] => emit_catch_store(compiler, param)?,
                _ => return Err(CompileError::TooManyCatchParameters),
            }
            emit_block(compiler, catch_block)?;
            compiler.emit_label(end);
            Ok(())
        }

        Statement::Label { name, block } => {
            compiler.emit_label(format!("USER_{}", name));
            let is_loop = block.iter().any(|s| {
                matches!(
                    s.elem,
                    Statement::While { .. }
                        | Statement::DoWhile { .. }
                        | Statement::ForInfinite { .. }
                        | Statement::ForLoop { .. }
                        | Statement::ForList(_)
                        | Statement::ForKeyValue(_)
                        | Statement::ForRange(_)
                )
            });
            if is_loop {
                let end = compiler.new_label();
                let cleanups = ctx(compiler).cleanups.len();
                ctx(compiler).pending_loop_name =
                    Some((name.as_str().to_owned(), end.clone(), cleanups));
                let res = emit_block(compiler, block);
                ctx(compiler).pending_loop_name = None;
                res?;
                compiler.emit_label(end);
                return Ok(());
            }
            let end = compiler.new_label();
            let cleanups = ctx(compiler).cleanups.len();
            ctx(compiler).loops.push(LoopLabels {
                name: Some(name.as_str().to_owned()),
                cleanups,
                break_cleanups: cleanups,
                continue_label: end.clone(),
                break_label: end.clone(),
                block: true,
            });
            let res = emit_block(compiler, block);
            ctx(compiler).loops.pop();
            res?;
            compiler.emit_label(end);
            Ok(())
        }

        Statement::Goto(name) => {
            let depth = ctx(compiler)
                .label_iterators
                .get(name.as_str())
                .copied()
                .unwrap_or(0);
            for _ in depth.max(1)..ctx(compiler).iterators {
                compiler.emit_ins(Instruction::IterPop);
            }
            let label = Label::Named(format!("USER_{}", name));
            let in_try = ctx(compiler).try_depth > 0;
            compiler.emit_ins(if in_try {
                Instruction::TryJmp(label)
            } else {
                Instruction::JmpLoop(label)
            });
            Ok(())
        }

        Statement::ForInfinite { block } => {
            let head = compiler.new_label();
            let end = compiler.new_label();
            compiler.emit_loop_label(head.clone());
            emit_loop_body(compiler, block, &head, &end)?;
            compiler.emit_ins(Instruction::JmpLoop(Label::Named(head)));
            compiler.emit_label(end);
            Ok(())
        }

        Statement::ForKeyValue(kv) => {
            super::versions::require(compiler.byond, ByondVersion::is_516, "for (k, v in list)")?;
            if let ForListVar::Place(value) = &kv.value {
                if safe_place(&unparenthesised(value)).is_some() {
                    return Err(CompileError::UnsupportedStatement(
                        "safe access (`?.`, `?:`, or `?[`) in the value of a key-value loop",
                    ));
                }
            }
            ctx(compiler).scopes.push(vec![]);
            let (key, value) = if let Some(var_type) = &kv.var_type {
                let key = match &kv.key {
                    ForListVar::Name(key) => {
                        refuse_visible_name(compiler, key.as_str())?;
                        let k = ctx(compiler)
                            .declare_typed_local(key.as_str(), var_type.type_path.to_string());
                        compiler.emit_ins(Instruction::PushVal(Value::Null));
                        compiler.emit_ins(Instruction::SetVar(Variable::Local(k)));
                        LoopVar::Var(Variable::Local(k))
                    }
                    ForListVar::Place(place) => {
                        declare_place_root(compiler, &kv.key, &kv.var_type)?;
                        LoopVar::Place(unparenthesised(place))
                    }
                };
                let body_line = kv
                    .block
                    .first()
                    .map(|s| s.location.line)
                    .or(ctx(compiler).next_line);
                if let Some(body_line) = body_line {
                    compiler.emit_ins(Instruction::DbgLine(body_line));
                }
                let value = match &kv.value {
                    ForListVar::Name(value) => {
                        refuse_visible_name(compiler, value.as_str())?;
                        let v = ctx(compiler).declare_typed_local(value.as_str(), String::new());
                        compiler.emit_ins(Instruction::PushVal(Value::Null));
                        compiler.emit_ins(Instruction::SetVar(Variable::Local(v)));
                        LoopVar::Var(Variable::Local(v))
                    }
                    ForListVar::Place(value) => LoopVar::Place(unparenthesised(value)),
                };
                compiler.emit_ins(Instruction::DbgLine(line));
                (key, value)
            } else {
                (
                    loop_target(compiler, &kv.key)?,
                    loop_target(compiler, &kv.value)?,
                )
            };
            compiler.cache = None;
            match &kv.in_list {
                Some(list) => emit_value(compiler, list)?,
                None => compiler.emit_ins(Instruction::GetVar(Variable::World)),
            }
            let nested = ctx(compiler).iterators > 0;
            if nested {
                compiler.emit_ins(Instruction::IterPush);
            }
            let input = kv.key_input_type.filter(|i| !i.is_empty()).or_else(|| {
                kv.var_type
                    .as_ref()
                    .map(|v| v.input_type)
                    .filter(|i| !i.is_empty())
            });
            let declared = match (&kv.var_type, &kv.key) {
                (Some(var_type), ForListVar::Name(_)) => {
                    LoopType::declared(var_type.type_path.to_string())
                }
                (None, ForListVar::Name(name)) => {
                    loop_type(compiler, &Expression::from(Term::Ident(name.clone())))
                }
                (_, ForListVar::Place(place)) => loop_type(compiler, &unparenthesised(place)),
            };
            let (filter, check) = match input {
                Some(input) => (crate::TypeFilter::from_bits_truncate(input.bits()), None),
                _ => loop_filter(compiler, &declared.path),
            };
            compiler.emit_ins(Instruction::IterLoad(20, filter));
            let head = compiler.new_label();
            let end = compiler.new_label();
            compiler.emit_loop_label(head.clone());
            compiler.emit_ins(Instruction::IterNext);
            if let LoopVar::Place(place) = &value {
                refuse_dereferenced_call(compiler, place)?;
            }
            let value = match value {
                LoopVar::Var(value) => StoredPlace::plain(value),
                LoopVar::Place(place) if !compiler.byond.evaluates_key_value_value_place() => {
                    place_var_without_its_code(compiler, &place, true)?
                }
                LoopVar::Place(place) => {
                    warn_pointer_index(compiler, &place);
                    compiler.place = true;
                    let kind = compiler.emit_inner_expr(place)?;
                    StoredPlace {
                        explicit_src: compiler.explicit_src,
                        ..StoredPlace::plain(loop_var(compiler, kind)?)
                    }
                }
            };
            emit_store_to(
                compiler,
                Instruction::KeyValueIter(value.var),
                Instruction::KeyValueIter(value.cached_as),
                value.explicit_src,
            );
            compiler.end_assignment_statement();
            match &key {
                LoopVar::Var(key) => compiler.emit_ins(Instruction::SetVar(key.clone())),
                LoopVar::Place(place) => emit_store(compiler, place)?,
            }
            compiler.emit_ins(Instruction::Jz(Label::Named(end.clone())));
            if let Some(path) = check {
                match key {
                    LoopVar::Var(key) => compiler.emit_ins(Instruction::GetVar(key)),
                    LoopVar::Place(place) => {
                        emit_value(compiler, &place)?;
                    }
                }
                compiler.emit_ins(Instruction::PushVal(Value::Path(path)));
                compiler.emit_ins(Instruction::IsType);
                compiler.emit_ins(Instruction::Test);
                compiler.emit_ins(Instruction::JzLoop(Label::Named(head.clone())));
            }
            ctx(compiler).iterators += 1;
            if nested {
                ctx(compiler).cleanups.push(Instruction::IterPop);
            }
            emit_loop_body(compiler, &kv.block, &head, &end)?;
            ctx(compiler).iterators -= 1;
            if nested {
                ctx(compiler).cleanups.pop();
            }
            compiler.emit_ins(Instruction::JmpLoop(Label::Named(head)));
            compiler.emit_label(end);
            if nested {
                compiler.emit_ins(Instruction::IterPop);
            }
            ctx(compiler).scopes.pop();
            Ok(())
        }

        Statement::Del(expr) => {
            emit_value(compiler, expr)?;
            let target = strip_parens(expr);
            if let Some((_, chain)) = safe_place(target).filter(|(_, chain)| chain.deref) {
                let clear = |var: Variable| vec![Instruction::SetVar(var)];
                if chain.writable(&SafeWrite::Change(&clear)) {
                    compiler.emit_ins(Instruction::PushVal(Value::Null));
                    emit_safe_write(compiler, target, None, SafeWrite::Change(&clear), false)?;
                }
            } else if let Some(split) = safe_place(target) {
                emit_safe_clear(compiler, target, split)?;
            } else if let Some(pointer) = pointer_without_operators(target)
                .filter(is_deletable_place)
                .map(
                    |pointer| match compiler.byond.keeps_operators_under_deref() {
                        true => target.clone(),
                        false => pointer,
                    },
                )
                .filter(|pointer| clears_place(compiler, pointer))
            {
                compiler.emit_ins(Instruction::PushVal(Value::Null));
                let kind = compiler.emit_inner_expr(pointer)?;
                let var = lvalue_var(compiler, kind)?;
                compiler.emit_ins(Instruction::SetVar(var));
            } else if is_deletable_place(target) && clears_place(compiler, target) {
                compiler.emit_ins(Instruction::PushVal(Value::Null));
                let kind = compiler.emit_inner_expr(target.clone())?;
                if kind == EvalKind::ListRef {
                    compiler.emit_ins(Instruction::ListSet);
                } else {
                    let var = lvalue_var(compiler, kind)?;
                    compiler.emit_ins(Instruction::SetVar(var));
                }
            }
            compiler.emit_ins(Instruction::Del);
            if is_src(target) {
                compiler.emit_ins(Instruction::End);
            }
            Ok(())
        }

        Statement::Crash(expr) => {
            match expr {
                Some(expr) => emit_value(compiler, expr)?,
                None => compiler.emit_ins(Instruction::PushVal(Value::Null)),
            }
            compiler.emit_ins(Instruction::Crash);
            Ok(())
        }
    }
}

fn constant_value(compiler: &mut Compiler, expr: &Expression) -> Result<Value, CompileError> {
    match super::fold::value(compiler, expr) {
        Some(super::fold::Constant::Number(n)) => return Ok(Value::Number(n + 0.0)),
        Some(super::fold::Constant::Text(t)) => {
            return Ok(Value::DMString(crate::operands::DMString(t)))
        }
        Some(super::fold::Constant::Null) => return Ok(Value::Null),
        Some(super::fold::Constant::Path(p)) => return Ok(Value::Path(p)),
        Some(super::fold::Constant::New) | None => {}
    }
    if let Expression::Base { term, follow } = strip_parens(expr) {
        if follow.is_empty() {
            match &term.elem {
                Term::Null => return Ok(Value::Null),
                Term::String(s) => return Ok(Value::DMString(super::strings::parse(s)?)),
                Term::Prefab(prefab) if prefab.vars.is_empty() => {
                    return Ok(Value::Path(prefab.path.to_string()))
                }
                Term::Resource(r) => return Ok(Value::Resource(r.to_string())),
                _ => {}
            }
        }
    }
    let _ = compiler;
    Err(CompileError::UnsupportedStatement(
        "`switch` case that is not a simple constant",
    ))
}

fn emit_for_init(compiler: &mut Compiler, init: &Statement, line: u32) -> Result<(), CompileError> {
    match init {
        Statement::Expr(Expression::Base { term, follow })
            if follow.is_empty() && matches!(term.elem, Term::Ident(_)) =>
        {
            Ok(())
        }
        Statement::Var(var) => emit_var_statement_then(compiler, var, true),
        Statement::Vars(vars) => {
            for var in vars {
                emit_var_statement_then(compiler, var, true)?;
            }
            Ok(())
        }
        other => emit_statement(compiler, other, line),
    }
}

fn text_read_ahead(compiler: &mut Compiler, var: &VarStatement, next_line: Option<u32>) {
    if var.var_type.flags.is_static() || var.var_type.flags.is_const() {
        return;
    }
    if let Some(after) = var
        .value
        .as_ref()
        .and_then(|v| after_leading_text(v, next_line))
    {
        compiler.emit_ins(Instruction::DbgLine(after));
        compiler.read_to = Some(after);
        compiler.line_pending = true;
    }
}

fn after_leading_text(expr: &Expression, next_line: Option<u32>) -> Option<u32> {
    match expr {
        Expression::Base { term, follow } => match (&term.elem, follow.first()) {
            (Term::InterpString(..), Some(f)) => Some(f.location.line),
            (Term::InterpString(..), None) => next_line,
            _ => None,
        },
        Expression::BinaryOp { lhs, rhs, .. } => {
            after_leading_text(lhs, Some(super::first_line(rhs)))
        }
        Expression::TernaryOp { cond, if_, .. } => {
            after_leading_text(cond, Some(super::first_line(if_)))
        }
        Expression::AssignOp { .. } => None,
    }
}

fn emit_var_statement_then(
    compiler: &mut Compiler,
    var: &VarStatement,
    null_first: bool,
) -> Result<(), CompileError> {
    emit_var_statement(compiler, var, null_first)?;
    if matches!(&var.value, Some(Expression::Base { term, follow })
        if follow.is_empty() && matches!(term.elem, Term::NewImplicit { .. }))
        && implicit_type_for(compiler, &var.var_type.type_path.to_string()).as_deref()
            == Some("/list")
    {
        compiler.end_assignment_statement();
    }
    Ok(())
}

fn refuse_visible_name(compiler: &mut Compiler, name: &str) -> Result<(), CompileError> {
    let builtin = match name {
        "src" | "usr" | "args" | "world" | "null" => true,
        "caller" | "callee" => compiler.byond.has_caller_and_callee(),
        _ => false,
    };
    if builtin {
        return Err(CompileError::BuiltinVarRedefined(name.to_owned()));
    }
    refuse_shadowing(compiler, name)
}

fn refuse_shadowing(compiler: &mut Compiler, name: &str) -> Result<(), CompileError> {
    if ctx(compiler).find_local(name).is_some()
        || ctx(compiler).find_static(name).is_some()
        || compiler.params.iter().any(|param| param == name)
    {
        return Err(CompileError::DuplicateDefinition(name.to_owned()));
    }
    Ok(())
}

fn emit_var_statement(
    compiler: &mut Compiler,
    var: &VarStatement,
    null_first: bool,
) -> Result<(), CompileError> {
    let in_clause;
    let var = match &var.value {
        Some(Expression::BinaryOp {
            op: dreammaker::ast::BinaryOp::In,
            lhs,
            ..
        }) => {
            let mut v = var.clone();
            v.value = Some((**lhs).clone());
            in_clause = v;
            &in_clause
        }
        _ => var,
    };
    if var.var_type.flags.is_static() {
        refuse_shadowing(compiler, var.name.as_str())?;
    } else {
        refuse_visible_name(compiler, var.name.as_str())?;
    }
    let folded = match &var.value {
        Some(value) if var.var_type.flags.is_const() => {
            super::fold::value(compiler, value).and_then(super::procs::local_const_value)
        }
        _ => None,
    };
    if var.var_type.flags.is_static() || var.var_type.flags.is_const() {
        let ty = var.var_type.type_path.to_string();
        let value = match &var.value {
            None => Some(dreammaker::constants::Constant::Null(None)),
            Some(value) => {
                let nowhere = dreammaker::Location {
                    file: dreammaker::FileId::UNKNOWN,
                    line: 0,
                    column: 0,
                };
                value.simple_evaluate(nowhere).ok().or(folded.clone())
            }
        };
        let constant = var.var_type.flags.is_const();
        let ctx = ctx(compiler);
        ctx.declare_static(var.name.as_str(), ty, value, var.value.clone(), constant);
        if let Some(folded) = folded {
            ctx.fold_last_static(var.name.as_str(), folded);
        }
        return Ok(());
    }
    let ty = var.var_type.type_path.to_string();
    compiler.implicit_type = implied_for(compiler, &ty, var.name.as_str());
    let slot_var = |compiler: &mut Compiler| {
        let slot = ctx(compiler).declare_typed_local(var.name.as_str(), ty.clone());
        Variable::Local(slot)
    };
    if null_first {
        let local = slot_var(compiler);
        compiler.emit_ins(Instruction::PushVal(Value::Null));
        compiler.emit_ins(Instruction::SetVar(local.clone()));
        if !var.list_sizes.is_empty() {
            compiler.implicit_type = None;
            let element = element_of(&var.name, &var.list_sizes);
            return match &var.value {
                Some(value) => emit_expr_statement(
                    compiler,
                    &Expression::AssignOp {
                        op: AssignOp::Assign,
                        lhs: Box::new(element),
                        rhs: Box::new(value.clone()),
                    },
                ),
                None => {
                    emit_value(compiler, &element)?;
                    compiler.emit_ins(Instruction::Pop);
                    Ok(())
                }
            };
        }
        if let Some(value) = &var.value {
            emit_value(compiler, value)?;
            compiler.emit_ins(Instruction::SetVar(local));
        }
        compiler.implicit_type = None;
        return Ok(());
    }
    let sized_list = matches!(&var.value, Some(Expression::Base { term, .. })
        if matches!(term.elem, Term::SizedList(_)));
    match &var.value {
        Some(value)
            if sized_list && (!ctx(compiler).loops.is_empty() || ctx(compiler).clear_new_vars) =>
        {
            compiler.implicit_type = None;
            let local = slot_var(compiler);
            compiler.emit_ins(Instruction::PushVal(Value::Null));
            compiler.emit_ins(Instruction::SetVar(local.clone()));
            emit_value(compiler, value)?;
            compiler.emit_ins(Instruction::SetVar(local));
        }
        Some(value) => {
            emit_value(compiler, value)?;
            compiler.implicit_type = None;
            let local = slot_var(compiler);
            compiler.emit_ins(Instruction::SetVar(local));
        }
        None => {
            compiler.implicit_type = None;
            let local = slot_var(compiler);
            if !ctx(compiler).loops.is_empty() || ctx(compiler).clear_new_vars {
                compiler.emit_ins(Instruction::PushVal(Value::Null));
                compiler.emit_ins(Instruction::SetVar(local));
            }
        }
    }
    if !var.list_sizes.is_empty() {
        emit_value(
            compiler,
            &Expression::from(Term::SizedList(var.list_sizes.clone())),
        )?;
        let in_range_loop = ctx(compiler)
            .cleanups
            .iter()
            .any(|cleanup| matches!(cleanup, Instruction::PopN(_)));
        if in_range_loop {
            compiler.warn_bug(
                Id::ByondSizedListLeftOnStack,
                SIZED_LIST_LEFT_BUG,
                LOOP_PLACE_CODE_OURS,
            );
        }
    }
    Ok(())
}

fn iterator_kind(list: &Expression) -> Option<(u32, &[Expression])> {
    let Expression::Base { term, follow } = strip_parens(list) else {
        return None;
    };
    if !follow.is_empty() {
        return None;
    }
    let Term::Call(name, args) = &term.elem else {
        return None;
    };
    let kind = match name.as_str() {
        "block" if args.len() == 2 => 6,
        "block" if (3..=6).contains(&args.len()) => 19,
        "view" => 7,
        "oview" => 8,
        "range" => 13,
        "orange" => 14,
        "viewers" => 15,
        "oviewers" => 16,
        "hearers" => 17,
        "ohearers" => 18,
        _ => return None,
    };
    if args.len() > 2 && kind != 19 {
        return None;
    }
    Some((kind, args))
}

fn loop_filter(compiler: &Compiler, ty: &str) -> (crate::TypeFilter, Option<String>) {
    use crate::TypeFilter as F;
    if ty.is_empty() {
        return (F::empty(), None);
    }
    if is_list_path(ty) {
        let element: String = ty
            .split('/')
            .filter(|part| !part.is_empty() && *part != "list")
            .map(|part| format!("/{part}"))
            .collect();
        let (filter, check) = match compiler.proc.tree.find(&element) {
            _ if element == "/world" => return (F::empty(), None),
            Some(_) if !element.is_empty() => element_filter(compiler, &element),
            _ => (F::empty(), None),
        };
        return (filter, check.or_else(|| Some("/list".to_owned())));
    }
    element_filter(compiler, ty)
}

fn element_filter(compiler: &Compiler, ty: &str) -> (crate::TypeFilter, Option<String>) {
    use crate::TypeFilter as F;
    let path = compiler
        .proc
        .tree
        .find(ty)
        .map(|t| t.get().path.clone())
        .unwrap_or_else(|| ty.to_owned());
    let under = |root: &str| path == root || path.starts_with(&format!("{}/", root));
    let filter = if under("/obj") {
        F::OBJ
    } else if under("/mob") {
        F::MOB
    } else if under("/turf") {
        F::TURF
    } else if under("/area") {
        F::AREA
    } else if under("/atom/movable") {
        F::MOB | F::OBJ
    } else if under("/atom") {
        F::MOB | F::OBJ | F::TURF | F::AREA
    } else {
        F::empty()
    };
    let unchecked = matches!(path.as_str(), "/mob" | "/turf" | "/area" | "/world");
    (filter, if unchecked { None } else { Some(path) })
}

pub(super) fn implied_for(compiler: &Compiler, ty: &str, name: &str) -> Option<super::Implied> {
    if ty.is_empty() {
        return Some(super::Implied::Untyped(name.to_owned()));
    }
    implicit_type_for(compiler, ty).map(super::Implied::Type)
}

fn implicit_type_for(compiler: &Compiler, ty: &str) -> Option<String> {
    if ty.is_empty() {
        return None;
    }
    if is_list_path(ty) {
        return Some("/list".to_owned());
    }
    let found = compiler.proc.tree.find(ty).map(|t| t.get().path.clone());
    match found {
        None if compiler.debugger => Some(ty.to_owned()),
        found => found,
    }
}

#[derive(Default)]
struct LoopType {
    path: String,
    checked_in_world_loop: bool,
}

impl LoopType {
    fn declared(path: impl Into<String>) -> LoopType {
        LoopType {
            path: path.into(),
            checked_in_world_loop: false,
        }
    }
}

const BUILTIN_LOOP_TYPES: [(&str, &str, &str, bool); 16] = [
    ("/atom", "contents", "/list", false),
    ("/atom", "appearance", "/image", true),
    ("/atom", "icon", "", false),
    ("/atom", "transform", "/matrix", true),
    ("/atom/movable", "particles", "/particles", true),
    ("/mob", "group", "/list/mob", false),
    ("/world", "mob", "", false),
    ("/world", "params", "/list", false),
    ("/sound", "atom", "", false),
    ("/image", "appearance", "/image", true),
    ("/image", "icon", "", false),
    ("/image", "transform", "/matrix", true),
    ("/image", "verbs", "/list", false),
    ("/callee", "args", "/list", false),
    ("/callee", "usr", "/mob", false),
    ("/pixloc", "loc", "/turf", false),
];

const COLON_LOOP_TYPES: [(&str, &str); 4] = [
    ("contents", "/list"),
    ("dir", ""),
    ("loc", "/atom"),
    ("mob", "/mob"),
];

fn loop_type(compiler: &Compiler, place: &Expression) -> LoopType {
    if safe_place(place).is_some() || is_untyped_place(place) {
        return LoopType::default();
    }
    let ctx = &compiler.proc;
    let implicit = bare_name(place).filter(|name| {
        ctx.find_local(name).is_none()
            && ctx.find_static(name).is_none()
            && !compiler.params.iter().any(|p| p == name)
    });
    match implicit {
        Some("usr") => return LoopType::declared("/mob"),
        Some("args") => return LoopType::declared("/list"),
        Some("src") if ctx.ty.is_root() => return LoopType::default(),
        Some("src") => return LoopType::declared(ctx.ty.get().path.clone()),
        _ => {}
    }
    let colon = colon_declaration(compiler, place);
    if let Some(colon) = colon.as_ref().filter(|c| c.untyped_receiver) {
        let builtin = colon.decl.get().location.file == dreammaker::FileId::BUILTINS;
        let found = place_name(place)
            .and_then(|name| COLON_LOOP_TYPES.iter().find(|(var, _)| *var == name))
            .filter(|_| builtin);
        if let Some((_, path)) = found {
            return LoopType::declared(*path);
        }
    }
    let Some(path) = super::procs::declared_type_path(compiler, place).or_else(|| {
        colon
            .as_ref()
            .map(|colon| colon.decl.get().var_type.type_path.to_string())
    }) else {
        return LoopType::default();
    };
    let builtin = super::procs::declared_member(compiler, place)
        .or(colon.map(|colon| colon.decl))
        .filter(|_| bare_name(place).is_none_or(|name| ctx.find_static(name).is_none()))
        .filter(|decl| decl.get().location.file == dreammaker::FileId::BUILTINS)
        .zip(place_name(place))
        .and_then(|(decl, name)| {
            let owner = &decl.ty().get().path;
            BUILTIN_LOOP_TYPES
                .iter()
                .find(|(ty, var, ..)| ty == owner && *var == name)
        });
    match builtin {
        Some(&(_, _, path, checked_in_world_loop)) => LoopType {
            path: path.to_owned(),
            checked_in_world_loop,
        },
        None => LoopType::declared(path),
    }
}

fn is_untyped_place(place: &Expression) -> bool {
    let Expression::Base { term, follow } = place else {
        return false;
    };
    let receiver = follow
        .split_last()
        .map_or(&[][..], |(_, receiver)| receiver);
    !matches!(
        term.elem,
        Term::Ident(_) | Term::GlobalIdent(_) | Term::Prefab(_)
    ) || follow.iter().any(|f| matches!(f.elem, Follow::Call(..)))
        || receiver
            .iter()
            .any(|f| matches!(f.elem, Follow::Index(..) | Follow::StaticField(_)))
}

struct ColonDeclaration<'a> {
    decl: dreammaker::objtree::VarDeclarationRef<'a>,
    untyped_receiver: bool,
}

fn colon_declaration<'a>(
    compiler: &Compiler<'a>,
    place: &Expression,
) -> Option<ColonDeclaration<'a>> {
    use dreammaker::ast::PropertyAccessKind as K;
    let Expression::Base { term, follow } = place else {
        return None;
    };
    let (last, base) = follow.split_last()?;
    let Follow::Field(K::Colon, name) = &last.elem else {
        return None;
    };
    let base = Expression::Base {
        term: term.clone(),
        follow: base.to_vec().into_boxed_slice(),
    };
    let receiver = super::procs::expr_type(compiler, &base);
    let decl = super::procs::colon_var(compiler, receiver, name.as_str())?;
    let untyped_receiver =
        receiver.is_none_or(|ty| super::procs::member_var(ty, name.as_str()).is_none());
    Some(ColonDeclaration {
        decl,
        untyped_receiver,
    })
}

fn place_name(place: &Expression) -> Option<&str> {
    let Expression::Base { term, follow } = place else {
        return None;
    };
    match (follow.last().map(|f| &f.elem), &term.elem) {
        (Some(Follow::Field(_, name)), _) | (None, Term::Ident(name)) => Some(name.as_str()),
        _ => None,
    }
}

fn is_list_path(ty: &str) -> bool {
    ty.split('/').any(|part| part == "list")
}

pub(super) fn list_type_of(compiler: &Compiler, expr: &Expression) -> Option<String> {
    if !super::procs::place_typed(expr) {
        return None;
    }
    super::procs::declared_type_path(compiler, expr)
        .filter(|p| is_list_path(p))
        .map(|_| "/list".to_owned())
}

fn find_loop(compiler: &mut Compiler, name: Option<&str>) -> Result<LoopLabels, CompileError> {
    let loops = &ctx(compiler).loops;
    let found = match name {
        None => loops.iter().rev().find(|l| !l.block),
        Some(name) => loops.iter().rev().find(|l| l.name.as_deref() == Some(name)),
    };
    found.cloned().ok_or(CompileError::UnsupportedStatement(
        "`break` or `continue` outside a loop",
    ))
}

fn emit_loop_body(
    compiler: &mut Compiler,
    block: &Block,
    continue_label: &str,
    break_label: &str,
) -> Result<(), CompileError> {
    let pending = ctx(compiler).pending_loop_name.take();
    let cleanups = ctx(compiler).cleanups.len();
    let (name, break_label, break_cleanups) = match pending {
        Some((name, end, at)) => (Some(name), end, at),
        None => (None, break_label.to_owned(), cleanups),
    };
    ctx(compiler).loops.push(LoopLabels {
        name,
        cleanups,
        break_cleanups,
        continue_label: continue_label.to_owned(),
        break_label,
        block: false,
    });
    let res = emit_block(compiler, block);
    ctx(compiler).loops.pop();
    res
}

fn saves_cache(compiler: &Compiler, start: usize) -> bool {
    compiler.nodes[start..].iter().any(|n| {
        matches!(n, Node::Instruction(i, _) if super::procs::touches_cache(i)
            || matches!(i, Instruction::CallGlob(..) | Instruction::CallGlobalArgList(_) | Instruction::ListGet))
    })
}

pub(super) fn keep_cache_across_value(
    compiler: &mut Compiler,
    start: usize,
    value: &Expression,
    element: bool,
) {
    let saves = std::mem::take(&mut compiler.global_field)
        || saves_cache(compiler, start)
        || unfolded_saves_cache(compiler, value);
    if !saves {
        return;
    }
    let key = element
        && compiler.nodes[start..].iter().any(|n| {
            matches!(n, Node::Instruction(i, _)
                if matches!(i, Instruction::ListGet) || touches_cache_key(i))
        });
    if key {
        compiler
            .nodes
            .insert(start, Node::Instruction(Instruction::PushCacheKey, ()));
    }
    compiler
        .nodes
        .insert(start, Node::Instruction(Instruction::PushCache, ()));
    if key {
        compiler.emit_ins(Instruction::PopCacheKey);
    }
    compiler.emit_ins(Instruction::PopCache);
}

fn unfolded_saves_cache(compiler: &mut Compiler, value: &Expression) -> bool {
    unfolded_has(compiler, value, |compiler, start| {
        compiler.global_field || saves_cache(compiler, start)
    })
}

pub(super) fn unfolded_has(
    compiler: &mut Compiler,
    value: &Expression,
    found: impl Fn(&Compiler, usize) -> bool,
) -> bool {
    compiler.speculate(|compiler, start| {
        compiler.no_fold = true;
        compiler.global_field = false;
        emit_value(compiler, value).is_ok() && found(compiler, start)
    })
}

fn unparenthesised(expr: &Expression) -> Expression {
    let mut expr = expr;
    while let Expression::Base { term, follow } = expr {
        match &term.elem {
            Term::Expr(inner) if follow.is_empty() => expr = inner,
            _ => break,
        }
    }
    expr.clone()
}

enum CatchPlace {
    Declared(CatchVar),
    Place(Expression),
}

fn catch_place(
    compiler: &Compiler,
    param: &Expression,
    left_out: &mut Vec<Expression>,
    stripped: &mut bool,
) -> Result<CatchPlace, CompileError> {
    match param {
        Expression::AssignOp { lhs, rhs, .. } => {
            left_out.push((**rhs).clone());
            *stripped = true;
            catch_place(compiler, lhs, left_out, stripped)
        }
        Expression::Base { term, follow } => {
            let operators = follow
                .iter()
                .rev()
                .take_while(|f| matches!(f.elem, Follow::Unary(op) if op != UnaryOp::Dereference))
                .count();
            *stripped |= operators > 0;
            let kept = &follow[..follow.len() - operators];
            if kept.is_empty() {
                match &term.elem {
                    Term::Expr(inner) => return catch_place(compiler, inner, left_out, stripped),
                    Term::CatchVar(var) => return Ok(CatchPlace::Declared((**var).clone())),
                    other => {
                        if let Some(argument) = only_argument(compiler, other)? {
                            *stripped = true;
                            return catch_place(compiler, &argument, left_out, stripped);
                        }
                    }
                }
            }
            Ok(CatchPlace::Place(Expression::Base {
                term: Box::new(Spanned::new(
                    term.location,
                    without_declarations(&term.elem),
                )),
                follow: kept.into(),
            }))
        }
        _ => Err(CompileError::ExpectedLValue),
    }
}

fn only_argument(compiler: &Compiler, term: &Term) -> Result<Option<Expression>, CompileError> {
    let args: &[Expression] = match term {
        Term::Call(name, args)
            if super::builtins::find(name.as_str())
                .is_some_and(|builtin| builtin.is_in(compiler.byond)) =>
        {
            args
        }
        Term::Alist(args) => {
            super::versions::require(compiler.byond, ByondVersion::is_516, "alist()")?;
            args
        }
        Term::List(args)
        | Term::Locate {
            args,
            in_list: None,
        }
        | Term::Input {
            args,
            input_type: None,
            in_list: None,
        } => args,
        Term::DynamicCall(args, called) if called.is_empty() => args,
        Term::Pick(args) => match &args[..] {
            [(None, arg)] => return Ok(Some(arg.clone())),
            _ => return Ok(None),
        },
        Term::NewMiniExpr { expr, args: None } => {
            let follow: Vec<_> = expr
                .fields
                .iter()
                .map(|field| {
                    Spanned::new(
                        dreammaker::Location::UNKNOWN,
                        Follow::Field(field.kind, field.ident.clone()),
                    )
                })
                .collect();
            return Ok(Some(Expression::Base {
                term: Box::new(Spanned::new(
                    dreammaker::Location::UNKNOWN,
                    Term::Ident(expr.ident.clone()),
                )),
                follow: follow.into(),
            }));
        }
        _ => return Ok(None),
    };
    let positional = match args {
        [rest @ .., last] if is_omitted(last) => rest,
        all => all,
    };
    Ok(match positional {
        [Expression::AssignOp {
            op: AssignOp::Assign,
            lhs,
            ..
        }] if bare_name(lhs).is_some() || is_string(lhs) => None,
        [arg] if !is_omitted(arg) => Some(arg.clone()),
        _ => None,
    })
}

fn is_omitted(expr: &Expression) -> bool {
    matches!(expr, Expression::Base { term, follow } if follow.is_empty() && term.elem == Term::Omitted)
}

fn is_string(expr: &Expression) -> bool {
    matches!(expr, Expression::Base { term, follow } if follow.is_empty() && matches!(term.elem, Term::String(_)))
}

fn without_declarations(term: &Term) -> Term {
    match term {
        Term::CatchVar(var) => Term::Ident(var.name.clone()),
        Term::Expr(inner) => match &**inner {
            Expression::Base { term, follow } => Term::Expr(Box::new(Expression::Base {
                term: Box::new(Spanned::new(
                    term.location,
                    without_declarations(&term.elem),
                )),
                follow: follow.clone(),
            })),
            other => Term::Expr(Box::new(other.clone())),
        },
        other => other.clone(),
    }
}

fn emit_catch_store(compiler: &mut Compiler, param: &Expression) -> Result<(), CompileError> {
    let declarations = crate::syntax::catch_declarations(std::slice::from_ref(param));
    for var in &declarations {
        if var.var_type.flags.is_const() {
            return Err(CompileError::ExpectedLValue);
        }
        if is_malformed_global(var) {
            return Err(CompileError::UnsupportedStatement(CATCH_GLOBAL_MALFORMED));
        }
        let statement = VarStatement {
            var_type: var.var_type.clone(),
            name: var.name.clone(),
            value: None,
            list_sizes: Default::default(),
        };
        emit_var_statement(compiler, &statement, false)?;
    }
    let mut left_out = vec![];
    let mut stripped = false;
    let place = catch_place(compiler, param, &mut left_out, &mut stripped)?;
    for code in &left_out {
        check_skipped_catch_code(compiler, code)?;
    }
    if stripped {
        compiler.warn_bug(Id::ByondCatchSkipsEvaluation, CATCH_SKIPS_BUG, CATCH_OURS);
    }
    let place = match place {
        CatchPlace::Declared(var) if var.then_dot => {
            compiler.emit_ins(Instruction::SetVar(Variable::Dot));
            return Ok(());
        }
        CatchPlace::Declared(var) if !var.sizes.is_empty() => {
            compiler.warn_bug(
                Id::ByondCatchStoresThroughCache,
                CATCH_CACHE_BUG,
                CATCH_OURS,
            );
            compiler.emit_ins(Instruction::SetVar(Variable::CacheIndex));
            return Ok(());
        }
        CatchPlace::Declared(var) => Expression::from(Term::Ident(var.name.clone())),
        CatchPlace::Place(place) => place,
    };
    let (var, evaluates) = match &place {
        Expression::Base { term, follow } if follow.is_empty() => match &term.elem {
            Term::Ident(name) if name.as_str() == "global" => {
                return Err(CompileError::UnsupportedStatement(CATCH_GLOBAL_MALFORMED))
            }
            Term::ParentCall(args) if args.is_empty() => (
                Variable::DynamicProc(crate::operands::DMString(b"Call".to_vec())),
                true,
            ),
            Term::Null => (Variable::Null, true),
            _ => catch_place_var(compiler, &place)?,
        },
        _ => catch_place_var(compiler, &place)?,
    };
    if evaluates {
        compiler.warn_bug(
            Id::ByondCatchStoresThroughCache,
            CATCH_CACHE_BUG,
            CATCH_OURS,
        );
    }
    compiler.emit_ins(Instruction::SetVar(var));
    Ok(())
}

fn catch_place_var(
    compiler: &mut Compiler,
    place: &Expression,
) -> Result<(Variable, bool), CompileError> {
    let (dotted, place) = match place {
        Expression::Base { term, follow } if matches!(follow.last().map(|f| &f.elem), Some(Follow::Field(_, name)) if name.as_str() == ".") =>
        {
            let place = Expression::Base {
                term: term.clone(),
                follow: follow[..follow.len() - 1].into(),
            };
            (true, place)
        }
        place => (false, place.clone()),
    };
    let place = evaluated_as_dreammaker_does(place);
    let (stored, evaluates) = match place_var_unevaluated(compiler, &place, false) {
        Err(CompileError::ExpectedLValue) if ends_in_scoped_variable(&place) => {
            place_var_unevaluated(compiler, &place, true)?
        }
        stored => stored?,
    };
    match dotted {
        true => Ok((then_dot(stored.var), evaluates)),
        false => Ok((stored.var, evaluates)),
    }
}

fn evaluated_as_dreammaker_does(place: Expression) -> Expression {
    let Expression::Base { term, follow } = place else {
        return place;
    };
    let split = match follow.iter().rposition(|f| f.elem.is_safe()) {
        Some(at) => at,
        None if matches!(term.elem, Term::GlobalIdent(_))
            && matches!(follow.first().map(|f| &f.elem), Some(Follow::Field(..))) =>
        {
            0
        }
        None => return Expression::Base { term, follow },
    };
    let location = term.location;
    let evaluated = Expression::Base {
        term,
        follow: follow[..split].into(),
    };
    let unsafe_kind = |kind: PropertyAccessKind| match kind {
        PropertyAccessKind::SafeDot => PropertyAccessKind::Dot,
        PropertyAccessKind::SafeColon => PropertyAccessKind::Colon,
        other => other,
    };
    let rest = follow[split..].iter().map(|f| {
        let elem = match &f.elem {
            Follow::Field(kind, name) => Follow::Field(unsafe_kind(*kind), name.clone()),
            Follow::Call(kind, name, args) => {
                Follow::Call(unsafe_kind(*kind), name.clone(), args.clone())
            }
            Follow::Index(_, index) => Follow::Index(ListAccessKind::Normal, index.clone()),
            other => other.clone(),
        };
        Spanned::new(f.location, elem)
    });
    Expression::Base {
        term: Box::new(Spanned::new(location, Term::Expr(Box::new(evaluated)))),
        follow: rest.collect(),
    }
}

fn then_dot(var: Variable) -> Variable {
    match var {
        Variable::SetCache(object, field) => Variable::SetCache(object, Box::new(then_dot(*field))),
        other => Variable::SetCache(Box::new(other), Box::new(Variable::Dot)),
    }
}

fn is_malformed_global(var: &CatchVar) -> bool {
    var.name.as_str() == "global" && var.var_type.type_path.is_empty()
}

const CATCH_GLOBAL_MALFORMED: &str =
    "`catch(global)`, `catch(var/global)`, or `catch(list(global))`, because DreamMaker generates malformed bytecode for them";
const CATCH_SKIPS_BUG: &str = "`catch` parameter with an operator, an assignment, an initializer, or a built-in proc call (such as `catch(a++)`, `catch(var/e = f())`, or `catch(list(a))`): DreamMaker stores the exception and skips evaluating the rest";
const CATCH_CACHE_BUG: &str = "`catch` parameter that requires evaluation (such as `catch(L[1])`, `catch(a.f().n)`, or `catch(null)`): DreamMaker skips evaluating the target and stores the exception through whatever the cache last held";
const CATCH_OURS: &str = ", and dmasm reproduces this behavior";

fn check_skipped_catch_code(
    compiler: &mut Compiler,
    skipped: &Expression,
) -> Result<(), CompileError> {
    let mut terms = vec![];
    let mut keys = vec![];
    crate::syntax::walk_expression(skipped, &mut |node| {
        let args: &[Expression] = match node {
            crate::syntax::Node::Expression(term @ Expression::Base { .. }) => {
                terms.push(term);
                return;
            }
            crate::syntax::Node::Term(
                Term::Call(_, args)
                | Term::GlobalCall(_, args)
                | Term::SelfCall(args)
                | Term::ParentCall(args)
                | Term::List(args)
                | Term::Alist(args)
                | Term::DynamicCall(_, args)
                | Term::Input { args, .. }
                | Term::Locate { args, .. }
                | Term::ExternalCall { args, .. },
            )
            | crate::syntax::Node::Follow(Follow::Call(_, _, args)) => args,
            crate::syntax::Node::Term(
                Term::NewImplicit { args: Some(args) }
                | Term::NewPrefab {
                    args: Some(args), ..
                }
                | Term::NewMiniExpr {
                    args: Some(args), ..
                },
            ) => args,
            _ => return,
        };
        for arg in args {
            if let Expression::AssignOp {
                op: AssignOp::Assign,
                lhs,
                ..
            } = arg
            {
                if bare_name(lhs).is_some() {
                    keys.push(&**lhs as *const Expression);
                }
            }
        }
    });
    terms.retain(|term| !keys.contains(&(*term as *const Expression)));
    for term in terms {
        if declared_later(compiler, term) {
            continue;
        }
        match compiler.speculate(|compiler, _| compiler.emit_expr(term.clone()).map(drop)) {
            Err(CompileError::UndefinedVar(name))
                if !compiler
                    .proc
                    .block_locals
                    .iter()
                    .any(|(_, names)| names.contains(&name)) =>
            {
                return Err(CompileError::UndefinedVar(name))
            }
            Err(error @ CompileError::NotInByond { .. }) => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

fn declared_later(compiler: &Compiler, term: &Expression) -> bool {
    let Expression::Base { term, .. } = term else {
        return false;
    };
    let Term::Ident(name) = &term.elem else {
        return false;
    };
    let ctx = &compiler.proc;
    let Some((scope, _)) = ctx
        .block_locals
        .iter()
        .rev()
        .find(|(_, names)| names.contains(name.as_str()))
    else {
        return false;
    };
    !ctx.scopes[*scope..].iter().any(|declared| {
        declared
            .iter()
            .any(|(declared, _)| declared == name.as_str())
    })
}

fn is_var_chain(expr: &Expression) -> bool {
    use dreammaker::ast::PropertyAccessKind as K;
    let Expression::Base { term, follow } = expr else {
        return false;
    };
    matches!(
        term.elem,
        Term::Ident(_) | Term::GlobalIdent(_) | Term::Null
    ) && follow
        .iter()
        .all(|f| matches!(f.elem, Follow::Field(K::Dot | K::Colon, _)))
}

enum LoopVar<V> {
    Var(V),
    Place(Expression),
}

fn emit_store(compiler: &mut Compiler, place: &Expression) -> Result<(), CompileError> {
    if let Some(split) = safe_place(place) {
        return emit_safe_loop_store(compiler, place, split);
    }
    warn_pointer_index(compiler, place);
    compiler.place = false;
    let kind = compiler.emit_inner_expr(place.clone())?;
    if kind == EvalKind::ListRef {
        compiler.emit_ins(Instruction::ListSet);
        return Ok(());
    }
    let var = loop_var(compiler, kind)?;
    compiler.emit_ins(Instruction::SetVar(var));
    compiler.end_assignment_statement();
    Ok(())
}

fn loop_var(compiler: &mut Compiler, kind: EvalKind) -> Result<Variable, CompileError> {
    match kind {
        EvalKind::Var(Variable::Null) => Ok(Variable::Null),
        kind => lvalue_var(compiler, kind),
    }
}

fn loop_target(
    compiler: &mut Compiler,
    var: &ForListVar,
) -> Result<LoopVar<Variable>, CompileError> {
    match var {
        ForListVar::Name(name) => {
            let kind = compiler.emit_find_var(name.clone())?;
            Ok(LoopVar::Var(lvalue_var(compiler, kind)?))
        }
        ForListVar::Place(place) => {
            let place = unparenthesised(place);
            refuse_dereferenced_proc_call(compiler, &place)?;
            Ok(LoopVar::Place(place))
        }
    }
}

struct StoredPlace {
    var: Variable,
    cached_as: Variable,
    explicit_src: bool,
}

impl StoredPlace {
    fn plain(var: Variable) -> StoredPlace {
        StoredPlace {
            var: var.clone(),
            cached_as: var,
            explicit_src: false,
        }
    }
}

fn dereferenced(place: &Expression) -> Option<(&Term, &[Spanned<Follow>])> {
    let Expression::Base { term, follow } = place else {
        return None;
    };
    match follow.split_last() {
        Some((last, operand)) if matches!(last.elem, Follow::Unary(UnaryOp::Dereference)) => {
            Some((&term.elem, operand))
        }
        _ => None,
    }
}

fn refuse_dereferenced_proc_call(
    compiler: &Compiler,
    place: &Expression,
) -> Result<(), CompileError> {
    let Some((term, operand)) = dereferenced(place) else {
        return Ok(());
    };
    let user_proc = |ty: dreammaker::objtree::TypeRef, name: &Ident| {
        ty.get_proc_declaration(name.as_str())
            .is_some_and(|d| !d.location.is_builtins())
    };
    let calls_a_proc = match (operand.last(), term) {
        (Some(_), Term::Expr(_)) => false,
        (Some(last), _) => matches!(last.elem, Follow::Call(..)),
        (None, Term::SelfCall(_)) => true,
        (None, Term::Call(name, _)) => user_proc(compiler.proc.ty, name),
        (None, Term::GlobalCall(name, _)) => user_proc(compiler.proc.tree.root(), name),
        (None, _) => false,
    };
    if calls_a_proc {
        return Err(CompileError::ExpectedLValue);
    }
    Ok(())
}

fn refuse_dereferenced_call(compiler: &Compiler, place: &Expression) -> Result<(), CompileError> {
    refuse_dereferenced_proc_call(compiler, place)?;
    let Some((term, operand)) = dereferenced(place) else {
        return Ok(());
    };
    if compiler.byond.keeps_loop_variable_deref_chain() {
        return Ok(());
    }
    let named = matches!(
        term,
        Term::Ident(_) | Term::GlobalIdent(_) | Term::Prefab(_)
    );
    let parent_call = matches!(term, Term::ParentCall(_)) && operand.is_empty();
    let computed_inside = operand.iter().any(|f| matches!(f.elem, Follow::Call(..)))
        || operand[..operand.len().saturating_sub(1)]
            .iter()
            .any(|f| matches!(f.elem, Follow::Index(..)));
    if (!named && !parent_call) || computed_inside {
        return Err(CompileError::ExpectedLValue);
    }
    Ok(())
}

fn safe_receiver_follows(place: &Expression) -> Option<usize> {
    match place {
        Expression::Base { follow, .. } => follow.iter().position(|f| is_safe_follow(&f.elem)),
        _ => None,
    }
}

fn safe_place_var_without_its_code(
    compiler: &mut Compiler,
    place: &Expression,
) -> Result<StoredPlace, CompileError> {
    use dreammaker::ast::{ListAccessKind as L, PropertyAccessKind as K};
    let Expression::Base { term, follow } = place else {
        return Err(CompileError::ExpectedLValue);
    };
    let receivers = follow
        .iter()
        .position(|f| is_safe_follow(&f.elem))
        .ok_or(CompileError::ExpectedLValue)?;
    let plain = |kind: K| match kind {
        K::SafeDot => K::Dot,
        K::SafeColon => K::Colon,
        kind => kind,
    };
    let follow = follow
        .iter()
        .map(|f| {
            let elem = match &f.elem {
                Follow::Field(kind, name) => Follow::Field(plain(*kind), name.clone()),
                Follow::Call(kind, name, args) => {
                    Follow::Call(plain(*kind), name.clone(), args.clone())
                }
                Follow::Index(L::Safe, index) => Follow::Index(L::Normal, index.clone()),
                elem => elem.clone(),
            };
            Spanned::new(f.location, elem)
        })
        .collect();
    let plain_place = Expression::Base {
        term: term.clone(),
        follow,
    };
    let mut stored = place_var_without_its_code(compiler, &plain_place, false)?;
    for _ in 0..=receivers {
        if let Variable::SetCache(_, rest) = stored.var {
            stored.var = *rest;
        }
    }
    stored.cached_as = stored.var.clone();
    compiler.warn_bug(
        Id::ByondLoopPlaceCodeDropped,
        LOOP_PLACE_CODE_BUG,
        LOOP_PLACE_CODE_OURS,
    );
    Ok(stored)
}

fn step_as_dreammaker_reads_it(
    compiler: &mut Compiler,
    step: &Expression,
) -> Result<Expression, CompileError> {
    let Expression::Base { term, follow } = step else {
        return Ok(step.clone());
    };
    if matches!(term.elem, Term::ParentCall(_) | Term::SelfCall(_)) && follow.is_empty() {
        return Err(CompileError::UnsupportedStatement(STEP_CALL_CRASHES));
    }
    let simple_base = matches!(
        term.elem,
        Term::Ident(_)
            | Term::GlobalIdent(_)
            | Term::Null
            | Term::Int(_)
            | Term::Float(_)
            | Term::String(_)
            | Term::Resource(_)
    );
    let Some((last, before)) = follow.split_last() else {
        return Ok(step.clone());
    };
    let plain_fields = before.iter().all(|f| {
        matches!(
            f.elem,
            Follow::Field(PropertyAccessKind::Dot | PropertyAccessKind::Colon, _)
        )
    });
    if !simple_base || !plain_fields {
        return Ok(step.clone());
    }
    match last.elem {
        Follow::Call(PropertyAccessKind::Dot | PropertyAccessKind::Colon, ..) => {
            Err(CompileError::UnsupportedStatement(STEP_CALL_CRASHES))
        }
        Follow::Index(ListAccessKind::Normal, _)
        | Follow::Unary(UnaryOp::PostIncr | UnaryOp::PostDecr) => {
            compiler.warn_bug(
                Id::ByondStepSuffixDropped,
                STEP_SUFFIX_BUG,
                LOOP_PLACE_CODE_OURS,
            );
            Ok(Expression::Base {
                term: term.clone(),
                follow: before.into(),
            })
        }
        _ => Ok(step.clone()),
    }
}

fn element_of(name: &Ident, sizes: &[Expression]) -> Expression {
    Expression::Base {
        term: Box::new(Spanned::new(
            dreammaker::Location::UNKNOWN,
            Term::Ident(name.clone()),
        )),
        follow: sizes
            .iter()
            .map(|size| {
                Spanned::new(
                    dreammaker::Location::UNKNOWN,
                    Follow::Index(ListAccessKind::Normal, Box::new(size.clone())),
                )
            })
            .collect(),
    }
}

fn declare_place_root(
    compiler: &mut Compiler,
    var: &ForListVar,
    var_type: &Option<dreammaker::ast::VarType>,
) -> Result<(), CompileError> {
    let (ForListVar::Place(_), Some(var_type), Some(name)) = (var, var_type, var.declared_name())
    else {
        return Ok(());
    };
    refuse_visible_name(compiler, name.as_str())?;
    let slot = ctx(compiler).declare_typed_local(name.as_str(), var_type.type_path.to_string());
    compiler.emit_ins(Instruction::PushVal(Value::Null));
    compiler.emit_ins(Instruction::SetVar(Variable::Local(slot)));
    Ok(())
}

fn place_var_without_its_code(
    compiler: &mut Compiler,
    place: &Expression,
    in_place: bool,
) -> Result<StoredPlace, CompileError> {
    let (stored, evaluates) = place_var_unevaluated(compiler, place, in_place)?;
    if evaluates {
        compiler.warn_bug(
            Id::ByondLoopPlaceCodeDropped,
            LOOP_PLACE_CODE_BUG,
            LOOP_PLACE_CODE_OURS,
        );
    }
    Ok(stored)
}

fn place_var_unevaluated(
    compiler: &mut Compiler,
    place: &Expression,
    in_place: bool,
) -> Result<(StoredPlace, bool), CompileError> {
    let (mut var, mut evaluates, explicit_src) = compiler.speculate(|compiler, start| {
        compiler.place = in_place;
        let kind = compiler.emit_inner_expr(place.clone())?;
        let var = loop_var(compiler, kind)?;
        Ok::<_, CompileError>((var, compiler.nodes.len() > start, compiler.explicit_src))
    })?;
    let cached_as = var.clone();
    if super::unary::is_dereference(&var) && !compiler.byond.keeps_loop_variable_deref_chain() {
        while let Variable::SetCache(_, field) = var {
            var = *field;
            evaluates = true;
        }
    }
    Ok((
        StoredPlace {
            var,
            cached_as,
            explicit_src,
        },
        evaluates,
    ))
}

fn emit_store_to(
    compiler: &mut Compiler,
    store: Instruction,
    cached_as: Instruction,
    explicit_src: bool,
) {
    let mut cache = compiler.cache.clone();
    let mut model = cached_as;
    super::procs::track_cache(&mut cache, &mut model, &mut explicit_src.clone());
    compiler.explicit_src = explicit_src;
    compiler.emit_ins(store);
    compiler.cache = cache;
}

fn ends_in_scoped_variable(place: &Expression) -> bool {
    matches!(place, Expression::Base { follow, .. }
        if matches!(follow.last().map(|f| &f.elem), Some(Follow::StaticField(_))))
}

fn lvalue_var(compiler: &mut Compiler, kind: EvalKind) -> Result<Variable, CompileError> {
    match kind {
        EvalKind::Var(var) if compiler.is_writable(&var) => Ok(var),
        EvalKind::Field(builder, field) => compiler.written_field(builder, field),
        EvalKind::ListRef => {
            compiler.emit_ins(Instruction::SetVar(Variable::CacheKey));
            compiler.emit_ins(Instruction::SetVar(Variable::Cache));
            Ok(Variable::CacheIndex)
        }
        _ => Err(CompileError::ExpectedLValue),
    }
}

fn clears_place(compiler: &mut Compiler, place: &Expression) -> bool {
    compiler.speculate(
        |compiler, _| match compiler.emit_inner_expr(place.clone()) {
            Ok(EvalKind::Var(var)) => compiler.is_writable(&var),
            Ok(EvalKind::Field(builder, field)) => {
                if compiler.is_constant_field(&field) {
                    return false;
                }
                let mut var = builder.get_field(field);
                while let Variable::SetCache(_, rest) = var {
                    var = *rest;
                }
                match &var {
                    Variable::Global(_) => compiler.is_writable(&var),
                    _ => true,
                }
            }
            Ok(EvalKind::ListRef) => true,
            _ => false,
        },
    )
}

fn pointer_without_operators(expr: &Expression) -> Option<Expression> {
    let Expression::Base { term, follow } = expr else {
        return None;
    };
    let (deref, operand) = follow.split_last()?;
    if !matches!(deref.elem, Follow::Unary(UnaryOp::Dereference)) {
        return None;
    }
    let mut term = term.clone();
    let mut operand = operand.to_vec();
    let mut stripped = false;
    loop {
        while matches!(operand.last().map(|f| &f.elem), Some(Follow::Unary(_))) {
            operand.pop();
            stripped = true;
        }
        match (&term.elem, operand.is_empty()) {
            (Term::Expr(inner), true) => {
                let Expression::Base {
                    term: inner_term,
                    follow: inner_follow,
                } = &**inner
                else {
                    return None;
                };
                stripped = true;
                operand = inner_follow.to_vec();
                term = inner_term.clone();
            }
            _ => break,
        }
    }
    if !stripped {
        return None;
    }
    operand.push(deref.clone());
    Some(Expression::Base {
        term,
        follow: operand.into_boxed_slice(),
    })
}

fn is_deletable_place(expr: &Expression) -> bool {
    let Expression::Base { term, follow } = expr else {
        return false;
    };
    let last = follow.len().saturating_sub(1);
    match follow.last().map(|f| &f.elem) {
        Some(Follow::Unary(UnaryOp::Dereference)) => is_deletable_place(&Expression::Base {
            term: term.clone(),
            follow: follow[..last].to_vec().into_boxed_slice(),
        }),
        None => match &term.elem {
            Term::Ident(name) => name.as_str() != "world",
            Term::GlobalIdent(_) => true,
            _ => false,
        },
        Some(Follow::Field(
            dreammaker::ast::PropertyAccessKind::Dot | dreammaker::ast::PropertyAccessKind::Colon,
            name,
        )) => {
            !matches!(name.as_str(), "type" | "parent_type")
                && follow[..last].iter().all(|f| {
                    matches!(
                        f.elem,
                        Follow::Field(..)
                            | Follow::StaticField(_)
                            | Follow::Call(..)
                            | Follow::Index(dreammaker::ast::ListAccessKind::Normal, _)
                    )
                })
        }
        Some(Follow::StaticField(_)) => true,
        Some(Follow::Index(dreammaker::ast::ListAccessKind::Normal, _)) => true,
        _ => false,
    }
}

fn is_src(expr: &Expression) -> bool {
    matches!(expr, Expression::Base { term, follow }
        if follow.is_empty() && matches!(&term.elem, Term::Ident(i) if i.as_str() == "src"))
}

fn strip_parens(expr: &Expression) -> &Expression {
    if let Expression::Base { term, follow } = expr {
        if follow.is_empty() {
            if let Term::Expr(inner) = &term.elem {
                return strip_parens(inner);
            }
        }
    }
    expr
}

pub(super) struct SafeChain {
    segments: Vec<Vec<Follow>>,
    last: Vec<Follow>,
    index: Option<Expression>,
    untyped: Vec<bool>,
    deref: bool,
}

pub(super) enum SafeWrite<'w> {
    Assign,
    Change(&'w dyn Fn(Variable) -> Vec<Instruction>),
    Logical { or: bool },
}

pub(super) fn is_safe_follow(f: &Follow) -> bool {
    use dreammaker::ast::{ListAccessKind as L, PropertyAccessKind as K};
    matches!(
        f,
        Follow::Field(K::SafeDot | K::SafeColon, _)
            | Follow::Call(K::SafeDot | K::SafeColon, _, _)
            | Follow::Index(L::Safe, _)
    )
}

pub(super) fn safe_chain(follow: &[Follow]) -> Option<SafeChain> {
    use dreammaker::ast::{ListAccessKind as L, PropertyAccessKind as K};
    let (follow, deref) = match follow.split_last() {
        Some((Follow::Unary(UnaryOp::Dereference), place)) => (place, true),
        _ => (follow, false),
    };
    let mut segments: Vec<Vec<Follow>> = vec![];
    let mut untyped = vec![];
    let mut index = None;
    for (i, f) in follow.iter().enumerate() {
        let last = i + 1 == follow.len();
        if is_safe_follow(f) {
            untyped.push(matches!(
                f,
                Follow::Field(K::SafeColon, _) | Follow::Call(K::SafeColon, _, _)
            ));
        }
        match f {
            Follow::Field(K::SafeDot, name) => {
                segments.push(vec![Follow::Field(K::Dot, name.clone())])
            }
            Follow::Field(K::SafeColon, name) => {
                segments.push(vec![Follow::Field(K::Colon, name.clone())])
            }
            Follow::Call(K::SafeDot, name, args) => {
                segments.push(vec![Follow::Call(K::Dot, name.clone(), args.clone())])
            }
            Follow::Call(K::SafeColon, name, args) => {
                segments.push(vec![Follow::Call(K::Colon, name.clone(), args.clone())])
            }
            Follow::Field(K::Dot | K::Colon, _) | Follow::Call(K::Dot | K::Colon, _, _) => {
                segments.last_mut()?.push(f.clone())
            }
            Follow::Index(L::Normal, e) if last => index = Some((**e).clone()),
            Follow::Index(L::Normal, _) | Follow::StaticField(_) => {
                segments.last_mut()?.push(f.clone())
            }
            Follow::Index(L::Safe, e) if last => {
                segments.push(vec![]);
                index = Some((**e).clone())
            }
            Follow::Index(L::Safe, e) => segments.push(vec![Follow::Index(L::Normal, e.clone())]),
            _ => return None,
        }
    }
    let last = segments.pop()?;
    Some(SafeChain {
        segments,
        last,
        index,
        untyped,
        deref,
    })
}

fn safe_place(expr: &Expression) -> Option<(Expression, SafeChain)> {
    let Expression::Base { term, follow } = expr else {
        return None;
    };
    let first = follow.iter().position(|f| is_safe_follow(&f.elem))?;
    let rest: Vec<Follow> = follow[first..].iter().map(|f| f.elem.clone()).collect();
    let chain = safe_chain(&rest)?;
    let base = Expression::Base {
        term: term.clone(),
        follow: follow[..first].to_vec().into_boxed_slice(),
    };
    Some((base, chain))
}

impl SafeWrite<'_> {
    fn assigns_into(&self) -> bool {
        match self {
            SafeWrite::Change(write) => write(Variable::Cache)
                .iter()
                .any(|ins| matches!(ins, Instruction::AssignInto(_))),
            _ => false,
        }
    }
}

impl SafeChain {
    fn has_segment_with_several_calls(&self) -> bool {
        self.segments
            .iter()
            .any(|s| s.iter().filter(|f| matches!(f, Follow::Call(..))).count() > 1)
    }

    fn fields(&self) -> Option<Vec<String>> {
        self.last
            .iter()
            .map(|f| match f {
                Follow::Field(_, name) => Some(name.to_string()),
                _ => None,
            })
            .collect()
    }

    fn computed(&self) -> (Vec<Follow>, Vec<Follow>) {
        let split = self
            .last
            .iter()
            .rposition(|f| !matches!(f, Follow::Field(..)))
            .map_or(0, |i| i + 1);
        (self.last[..split].to_vec(), self.last[split..].to_vec())
    }

    pub fn writable(&self, write: &SafeWrite) -> bool {
        match (self.fields(), write) {
            (Some(_), SafeWrite::Assign) => self.index.is_some(),
            (Some(_), SafeWrite::Change(_)) => true,
            (Some(_), SafeWrite::Logical { .. }) => true,
            (None, SafeWrite::Assign) => self.index.is_some(),
            (None, _) => {
                self.index.is_some()
                    || matches!(
                        self.last.last(),
                        Some(Follow::Field(..) | Follow::StaticField(_))
                    )
                    || self.deref && matches!(self.last.last(), Some(Follow::Call(..)))
            }
        }
    }
}

fn call_after_cache_use(compiler: &Compiler, start: usize) -> Option<usize> {
    let depth = compiler.expression_depth();
    let site = compiler
        .call_sites
        .iter()
        .filter(|site| site.depth == depth && site.args >= start)
        .min_by_key(|site| site.args)?;
    if !site.receiver_in_cache {
        return None;
    }
    compiler.nodes[site.args..site.call]
        .iter()
        .any(|n| matches!(n, Node::Instruction(i, _) if super::procs::touches_cache(i)))
        .then_some(site.call)
}

fn restore_receiver(compiler: &mut Compiler, call: usize) {
    compiler.warn_bug(
        Id::ByondSafeChainReceiver,
        SAFE_RECEIVER_BUG,
        SAFE_RECEIVER_OURS,
    );
    compiler
        .nodes
        .insert(call, Node::Instruction(Instruction::PushCache, ()));
    compiler
        .nodes
        .insert(call, Node::Instruction(Instruction::PopCache, ()));
}

fn chain_type<'a>(
    compiler: &Compiler<'a>,
    ty: Option<dreammaker::objtree::TypeRef<'a>>,
    after: super::procs::After,
    follow: &[Follow],
) -> (
    Option<dreammaker::objtree::TypeRef<'a>>,
    super::procs::After,
) {
    use super::procs::After;
    let (mut ty, mut after) = (ty, after);
    for f in follow {
        (ty, after) = match f {
            Follow::Field(kind, name) => (
                super::procs::field_var(compiler, ty, *kind, name.as_str(), after)
                    .and_then(|d| super::procs::declared_type(compiler, &d.get().var_type)),
                After::Typed,
            ),
            Follow::Index(..) => (None, After::Index),
            Follow::Call(access, name, _) => {
                super::procs::call_result(compiler, ty, *access, name.as_str())
            }
            Follow::StaticField(name) => (
                super::procs::scope_var(compiler, ty, name.as_str())
                    .and_then(|d| super::procs::declared_type(compiler, &d.get().var_type)),
                After::Typed,
            ),
            _ => (None, After::Typed),
        };
    }
    (ty, after)
}

fn check_written_fields<'a>(
    compiler: &Compiler<'a>,
    ty: Option<dreammaker::objtree::TypeRef<'a>>,
    after: super::procs::After,
    fields: &[Follow],
    written: bool,
) -> Result<(), CompileError> {
    let (mut ty, mut after, mut named) = (ty, after, false);
    for (at, f) in fields.iter().enumerate() {
        let Follow::Field(kind, name) = f else {
            unreachable!("only fields")
        };
        let decl = super::procs::field_var(compiler, ty, *kind, name.as_str(), after);
        super::procs::check_field(
            compiler,
            after,
            named,
            *kind,
            name.as_str(),
            decl.is_some(),
            false,
        )?;
        let field = super::procs::field_of(compiler, (ty, after), name.to_string());
        if written && at + 1 == fields.len() {
            compiler.refuse_constant(field)?;
        }
        named = super::procs::names_declared((ty, after), name.as_str());
        ty = decl.and_then(|d| super::procs::declared_type(compiler, &d.get().var_type));
        after = super::procs::After::Typed;
    }
    Ok(())
}

fn fields_var<'a>(
    compiler: &Compiler<'a>,
    ty: Option<dreammaker::objtree::TypeRef<'a>>,
    after: super::procs::After,
    fields: &[Follow],
) -> Variable {
    use dreammaker::ast::PropertyAccessKind;
    let Some((Follow::Field(_, last), path)) = fields.split_last() else {
        return Variable::Cache;
    };
    let mut builder = super::chain_builder::ChainBuilder::begin(Variable::Cache);
    let (mut ty, mut after) = (ty, after);
    for f in path {
        let Follow::Field(kind, name) = f else {
            unreachable!("only fields")
        };
        let decl = super::procs::field_var(compiler, ty, *kind, name.as_str(), after);
        let field = match decl.filter(|d| {
            super::procs::is_global_member(d)
                && matches!(kind, PropertyAccessKind::Dot | PropertyAccessKind::Colon)
        }) {
            Some(decl) => Field::Static(crate::operands::GlobalVar::named(
                name.as_str().as_bytes(),
                Some(crate::operands::StaticScope::of_type(&decl.ty().get().path)),
            )),
            None => Field::Named(name.as_str().to_owned()),
        };
        builder.append(field);
        ty = decl.and_then(|d| super::procs::declared_type(compiler, &d.get().var_type));
        after = super::procs::After::Typed;
    }
    builder.get_field(Field::Named(last.as_str().to_owned()))
}

type ChainStart<'a> = (
    Option<dreammaker::objtree::TypeRef<'a>>,
    super::procs::After,
);

fn emit_safe_segments<'a>(
    compiler: &mut Compiler<'a>,
    segments: Vec<Vec<Follow>>,
    untyped: &[bool],
    start: ChainStart<'a>,
    jump: impl Fn(Label) -> Instruction,
) -> Result<(Vec<String>, ChainStart<'a>), CompileError> {
    let (mut ty, mut after) = start;
    let mut untyped = untyped.iter();
    let mut ends = vec![];
    for segment in segments {
        if untyped.next() == Some(&true) {
            ty = None;
        }
        let end = compiler.new_label();
        compiler.emit_ins(jump(Label::Named(end.clone())));
        compiler.emit_ins(Instruction::PushCache);
        ends.push(end);
        let at = (ty, after);
        (ty, after) = chain_type(compiler, ty, after, &segment);
        let start = compiler.nodes.len();
        let kind = super::follow::emit_from_cache(compiler, segment, at.0, at.1)?;
        compiler.emit_move_to_stack(kind)?;
        if let Some(call) = call_after_cache_use(compiler, start) {
            restore_receiver(compiler, call);
        }
    }
    if untyped.next() == Some(&true) {
        ty = None;
    }
    Ok((ends, (ty, after)))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn emit_safe_chain_write<'a>(
    compiler: &mut Compiler<'a>,
    chain: SafeChain,
    start: (
        Option<dreammaker::objtree::TypeRef<'a>>,
        super::procs::After,
    ),
    static_var: Option<Variable>,
    value: Option<&Expression>,
    write: SafeWrite,
    value_form: bool,
) -> Result<(), CompileError> {
    if let (None, Some(Follow::Field(_, name))) = (&chain.index, chain.last.last()) {
        if super::procs::is_builtin_const_var(compiler, name.as_str()) {
            return Err(CompileError::ConstantWrite(name.to_string()));
        }
    }
    let deref = chain.deref;
    let place = |var: Variable| match deref {
        true => super::unary::at_last_field(var, Variable::PtrDeref),
        false => var,
    };
    let set_var = |var: Variable| match value_form {
        true => vec![Instruction::SetVarExpr(var)],
        false => vec![Instruction::SetVar(var)],
    };
    let write = match write {
        SafeWrite::Assign if deref => SafeWrite::Change(&set_var),
        write => write,
    };
    let restores_after_deref = deref && compiler.byond.derefs_safe_chain_before_restoring_cache();
    let restores_itself = match &write {
        SafeWrite::Change(write) => write(Variable::Cache).contains(&Instruction::PopCache),
        _ => false,
    };
    let fields = chain.fields();
    let computed = chain.computed();
    let jump = |end: Label| match value_form {
        true => Instruction::SetCacheJmpIfNull(end),
        false => Instruction::SetCachePopJmpIfNull(end),
    };
    let (mut ends, computed_type) =
        emit_safe_segments(compiler, chain.segments, &chain.untyped, start, jump)?;
    let end = compiler.new_label();
    compiler.emit_ins(jump(Label::Named(end.clone())));
    compiler.emit_ins(Instruction::PushCache);
    ends.push(end);
    let (ty, after) = chain_type(compiler, computed_type.0, computed_type.1, &computed.0);
    check_written_fields(
        compiler,
        ty,
        after,
        &computed.1,
        chain.index.is_none() && !deref,
    )?;
    let last_var = match &static_var {
        Some(var) => var.clone(),
        None => fields_var(compiler, ty, after, &computed.1),
    };
    let value_start = compiler.nodes.len();
    if let (Some(value), false) = (value, matches!(write, SafeWrite::Logical { .. })) {
        emit_value(compiler, value)?;
    }
    if fields.is_none() {
        let (mut computed, fields) = computed;
        let value_used_cache = compiler.nodes[value_start..]
            .iter()
            .any(|n| matches!(n, Node::Instruction(i, _) if super::procs::touches_cache(i)));
        let stores = match &write {
            SafeWrite::Assign => true,
            SafeWrite::Change(write) => matches!(
                write(Variable::Cache)[..],
                [Instruction::SetVar(_) | Instruction::SetVarExpr(_)]
            ),
            SafeWrite::Logical { .. } => false,
        };
        let static_target = fields.is_empty()
            && chain.index.is_none()
            && matches!(computed.last(), Some(Follow::StaticField(_)));
        if value_form && stores {
            compiler.emit_ins(Instruction::PushTop);
        }
        let mut var = None;
        let mut scoped_variable = None;
        if static_target {
            match (&static_var, computed.pop()) {
                (Some(global), _) => var = Some(global.clone()),
                (None, Some(Follow::StaticField(name))) if deref || !stores => {
                    let field = Variable::Field(crate::operands::DMString(name.as_str().into()));
                    scoped_variable = Some(match restores_after_deref {
                        true => Variable::Initial(Box::new(field)),
                        false => field,
                    })
                }
                _ => return Err(CompileError::ExpectedLValue),
            }
        }
        let skips_computed = static_var.is_some()
            && match deref {
                true => static_target && restores_after_deref,
                false => static_target && stores,
            };
        let reads_cache = !skips_computed
            && super::follow::last_scoped_static_after(compiler, computed_type, &computed)
                .is_none();
        if value_used_cache && reads_cache {
            compiler.warn_bug(
                Id::ByondSafeChainReceiver,
                SAFE_RECEIVER_BUG,
                SAFE_RECEIVER_OURS,
            );
            compiler.emit_ins(Instruction::PopCache);
            compiler.emit_ins(Instruction::PushCache);
        }
        if !skips_computed {
            let start = compiler.nodes.len();
            let (ty, after) = computed_type;
            let kind = super::follow::emit_from_cache(compiler, computed, ty, after)?;
            compiler.emit_move_to_stack(kind)?;
            if let Some(call) = call_after_cache_use(compiler, start) {
                restore_receiver(compiler, call);
            }
            if static_target {
                compiler.emit_ins(Instruction::SetVar(Variable::Cache));
            }
        }
        if !fields.is_empty() {
            compiler.emit_ins(Instruction::SetVar(Variable::Cache));
            var = Some(last_var);
        }
        if scoped_variable.is_some() {
            match deref {
                true if !restores_after_deref => {
                    super::follow::warn_scoped_variable_deref(compiler)
                }
                true => {}
                false => super::follow::warn_scoped_variable_update(compiler),
            }
            var = scoped_variable;
        }
        let mut holder_saved = true;
        if deref && var.is_none() && chain.index.is_none() && !restores_after_deref {
            return Err(CompileError::ExpectedLValue);
        }
        if restores_after_deref && chain.index.is_none() {
            if let Some(place) = var.take() {
                compiler.emit_ins(Instruction::GetVar(place));
            }
            if !stores {
                compiler.emit_ins(Instruction::PopCache);
                holder_saved = false;
            }
            compiler.emit_ins(Instruction::SetVar(Variable::CacheKey));
            var = Some(Variable::CacheKey);
        }
        if let Some(index) = chain.index {
            if let Some(var) = var {
                compiler.emit_ins(Instruction::GetVar(var));
            }
            emit_value(compiler, &index)?;
            if matches!(write, SafeWrite::Assign) {
                compiler.emit_ins(Instruction::ListSet);
            } else if restores_after_deref {
                compiler.emit_ins(Instruction::ListGet);
                if !stores {
                    compiler.emit_ins(Instruction::PopCache);
                    holder_saved = false;
                }
                compiler.emit_ins(Instruction::SetVar(Variable::CacheKey));
            } else {
                compiler.emit_ins(Instruction::PopCache);
                holder_saved = false;
                compiler.emit_ins(Instruction::SetVar(Variable::CacheKey));
                compiler.emit_ins(Instruction::SetVar(Variable::Cache));
            }
            var = Some(match restores_after_deref {
                true => Variable::CacheKey,
                false => Variable::CacheIndex,
            });
        }
        let var = place(var.expect("a field or an element"));
        match write {
            SafeWrite::Assign => {}
            SafeWrite::Change(write) => {
                for ins in write(var) {
                    compiler.emit_ins(match ins {
                        Instruction::SetVarExpr(var) => Instruction::SetVar(var),
                        ins => ins,
                    });
                }
            }
            SafeWrite::Logical { or } => {
                if !compiler.byond.keeps_safe_logical_null_tests() {
                    compiler.warn_bug(
                        Id::ByondSafeLogicalAssign,
                        SAFE_LOGICAL_BUG,
                        ", whereas dmasm keeps the `null` checks",
                    );
                }
                let end = Label::Named(compiler.new_label());
                compiler.emit_ins(Instruction::GetVar(var.clone()));
                match (value_form, or) {
                    (true, true) => compiler.emit_ins(Instruction::JmpOr(end.clone())),
                    (true, false) => compiler.emit_ins(Instruction::JmpAnd(end.clone())),
                    (false, _) => {
                        compiler.emit_ins(Instruction::Test);
                        compiler.emit_ins(if or {
                            Instruction::Jnz(end.clone())
                        } else {
                            Instruction::Jz(end.clone())
                        });
                    }
                }
                let start = compiler.nodes.len();
                emit_value(compiler, value.expect("a value"))?;
                let written = match keep_tested_place(compiler, start, &var) {
                    _ if deref => var.clone(),
                    written => written,
                };
                compiler.emit_ins(if value_form {
                    Instruction::SetVarExpr(written)
                } else {
                    Instruction::SetVar(written)
                });
                super::known_bugs::safe_logical_write(compiler, &var);
                let Label::Named(end) = end else {
                    unreachable!()
                };
                compiler.emit_label(end);
            }
        }
        if !holder_saved || restores_itself {
            if let Some(end) = ends.pop() {
                compiler.emit_label(end)
            }
        }
        for end in ends.into_iter().rev() {
            compiler.emit_ins(Instruction::PopCache);
            compiler.emit_label(end);
        }
        return Ok(());
    }
    match (write, chain.index) {
        (SafeWrite::Change(write), None) => {
            let pop_after = restores_after_deref
                || deref
                    && value.is_some()
                    && matches!(
                        write(Variable::Cache)[..],
                        [Instruction::SetVar(_) | Instruction::SetVarExpr(_)]
                    );
            if !pop_after && !restores_itself {
                compiler.emit_ins(Instruction::PopCache);
            }
            for ins in write(place(last_var.clone())) {
                match ins {
                    Instruction::SetVarExpr(var) if deref => {
                        compiler.emit_ins(Instruction::PushTop);
                        compiler.emit_ins(Instruction::SetVar(var));
                    }
                    ins => compiler.emit_ins(ins),
                }
            }
            if pop_after {
                compiler.emit_ins(Instruction::PopCache);
            }
            if let Some(end) = ends.pop() {
                compiler.emit_label(end)
            }
        }
        (SafeWrite::Assign, Some(index)) => {
            compiler.emit_ins(Instruction::PopCache);
            if value_form {
                compiler.emit_ins(Instruction::PushTop);
            }
            compiler.emit_ins(Instruction::GetVar(last_var.clone()));
            emit_value(compiler, &index)?;
            compiler.emit_ins(Instruction::ListSet);
            if let Some(end) = ends.pop() {
                compiler.emit_label(end)
            }
        }
        (SafeWrite::Change(write), Some(index)) if deref => {
            let assigns = value.is_some()
                && matches!(
                    write(Variable::Cache)[..],
                    [Instruction::SetVar(_) | Instruction::SetVarExpr(_)]
                );
            if assigns && value_form {
                compiler.emit_ins(Instruction::PushTop);
            }
            compiler.emit_ins(Instruction::GetVar(last_var.clone()));
            emit_value(compiler, &index)?;
            if restores_after_deref {
                compiler.emit_ins(Instruction::ListGet);
            }
            if !assigns {
                compiler.emit_ins(Instruction::PopCache);
            }
            compiler.emit_ins(Instruction::SetVar(Variable::CacheKey));
            let element = match restores_after_deref {
                true => Variable::CacheKey,
                false => {
                    compiler.emit_ins(Instruction::SetVar(Variable::Cache));
                    Variable::CacheIndex
                }
            };
            for ins in write(place(element)) {
                compiler.emit_ins(match ins {
                    Instruction::SetVarExpr(var) => Instruction::SetVar(var),
                    ins => ins,
                });
            }
            if assigns {
                compiler.emit_ins(Instruction::PopCache);
            }
            if let Some(end) = ends.pop() {
                compiler.emit_label(end)
            }
        }
        (SafeWrite::Change(write), Some(index)) => {
            let restore_first = compiler.byond.restores_cache_for_safe_element();
            if !restore_first && !restores_itself {
                warn_list_from_cache(compiler);
            }
            if restore_first && !restores_itself {
                compiler.emit_ins(Instruction::PopCache);
            }
            compiler.emit_ins(Instruction::GetVar(last_var.clone()));
            emit_value(compiler, &index)?;
            if !restore_first && !restores_itself {
                compiler.emit_ins(Instruction::PopCache);
            }
            compiler.emit_ins(Instruction::SetVar(Variable::CacheKey));
            compiler.emit_ins(Instruction::SetVar(Variable::Cache));
            for ins in write(Variable::CacheIndex) {
                compiler.emit_ins(ins);
            }
            if let Some(end) = ends.pop() {
                compiler.emit_label(end)
            }
        }
        (SafeWrite::Logical { or }, index) => {
            if !compiler.byond.keeps_safe_logical_null_tests() {
                compiler.warn_bug(
                    Id::ByondSafeLogicalAssign,
                    SAFE_LOGICAL_BUG,
                    ", whereas dmasm keeps the `null` checks",
                );
            }
            let element_deref = restores_after_deref && index.is_some();
            let pops_after = restores_after_deref && !element_deref;
            let restore_first = !pops_after
                && !element_deref
                && (index.is_none() || compiler.byond.restores_cache_for_safe_element());
            if !restore_first && !pops_after && !element_deref {
                warn_list_from_cache(compiler);
            }
            if restore_first {
                compiler.emit_ins(Instruction::PopCache);
            }
            let mut var = last_var.clone();
            if let Some(index) = index {
                compiler.emit_ins(Instruction::GetVar(var));
                emit_value(compiler, &index)?;
                if element_deref {
                    compiler.emit_ins(Instruction::ListGet);
                }
                if !restore_first && !pops_after {
                    compiler.emit_ins(Instruction::PopCache);
                }
                compiler.emit_ins(Instruction::SetVar(Variable::CacheKey));
                var = match element_deref {
                    true => Variable::CacheKey,
                    false => {
                        compiler.emit_ins(Instruction::SetVar(Variable::Cache));
                        Variable::CacheIndex
                    }
                };
            }
            let var = place(var);
            compiler.emit_ins(Instruction::GetVar(var.clone()));
            let end = ends.pop().expect("a segment");
            let tested = match pops_after {
                true => compiler.new_label(),
                false => end.clone(),
            };
            let label = Label::Named(tested.clone());
            match (value_form, or) {
                (true, true) => compiler.emit_ins(Instruction::JmpOr(label)),
                (true, false) => compiler.emit_ins(Instruction::JmpAnd(label)),
                (false, _) => {
                    compiler.emit_ins(Instruction::Test);
                    compiler.emit_ins(if or {
                        Instruction::Jnz(label)
                    } else {
                        Instruction::Jz(label)
                    });
                }
            }
            let start = compiler.nodes.len();
            emit_value(compiler, value.expect("a value"))?;
            let written = match keep_tested_place(compiler, start, &var) {
                _ if deref => var.clone(),
                written => written,
            };
            compiler.emit_ins(if value_form {
                Instruction::SetVarExpr(written)
            } else {
                Instruction::SetVar(written)
            });
            super::known_bugs::safe_logical_write(compiler, &var);
            if pops_after {
                compiler.emit_label(tested);
                compiler.emit_ins(Instruction::PopCache);
            }
            compiler.emit_label(end);
        }
        _ => unreachable!("not writable"),
    }
    for end in ends.into_iter().rev() {
        compiler.emit_ins(Instruction::PopCache);
        compiler.emit_label(end);
    }
    Ok(())
}

fn safe_start<'a>(
    compiler: &Compiler<'a>,
    base: &Expression,
) -> (
    Option<dreammaker::objtree::TypeRef<'a>>,
    super::procs::After,
) {
    let Expression::Base { term, follow } = base else {
        return (None, super::procs::After::Typed);
    };
    let (ty, after) = place_start(compiler, term);
    let follow: Vec<Follow> = follow.iter().map(|f| f.elem.clone()).collect();
    chain_type(compiler, ty, after, &follow)
}

fn place_start<'a>(
    compiler: &Compiler<'a>,
    term: &Spanned<Term>,
) -> (
    Option<dreammaker::objtree::TypeRef<'a>>,
    super::procs::After,
) {
    match &term.elem {
        Term::Call(..) | Term::GlobalCall(..) => super::procs::start_type(compiler, &term.elem),
        Term::Ident(name) if name.as_str() == "global" => {
            (Some(compiler.proc.tree.root()), super::procs::After::Typed)
        }
        _ => {
            let base = Expression::Base {
                term: Box::new(term.clone()),
                follow: Default::default(),
            };
            (
                super::procs::expr_type(compiler, &base),
                super::procs::After::Typed,
            )
        }
    }
}

pub(super) fn static_place(
    compiler: &Compiler,
    place: &Expression,
    indexed: bool,
) -> Option<Variable> {
    let Expression::Base { term, follow } = place else {
        return None;
    };
    let mut follow: Vec<Follow> = follow.iter().map(|f| f.elem.clone()).collect();
    if matches!(follow.last(), Some(Follow::Unary(UnaryOp::Dereference))) {
        follow.pop();
    }
    let (ty, after) = place_start(compiler, term);
    static_member(compiler, ty, &follow, indexed, after)
}

pub(super) fn static_member(
    compiler: &Compiler,
    ty: Option<dreammaker::objtree::TypeRef>,
    follow: &[Follow],
    indexed: bool,
    after: super::procs::After,
) -> Option<Variable> {
    let (name, decl) = last_member(compiler, ty, follow, indexed, after)?;
    if !super::procs::is_global_member(&decl) {
        return None;
    }
    Some(Variable::Global(crate::operands::GlobalVar::named(
        name.as_str().as_bytes(),
        Some(crate::operands::StaticScope::of_type(&decl.ty().get().path)),
    )))
}

fn declares_scoped_variable(compiler: &Compiler, place: &Expression) -> bool {
    let Expression::Base { term, follow } = place else {
        return false;
    };
    let mut follow: Vec<Follow> = follow.iter().map(|f| f.elem.clone()).collect();
    if matches!(follow.last(), Some(Follow::Unary(UnaryOp::Dereference))) {
        follow.pop();
    }
    let (ty, after) = place_start(compiler, term);
    matches!(follow.last(), Some(Follow::StaticField(_)))
        && last_member(compiler, ty, &follow, false, after)
            .is_some_and(|(_, decl)| !super::procs::is_global_member(&decl))
}

fn ends_at_constant_field(compiler: &Compiler, place: &Expression) -> bool {
    let Expression::Base { term, follow } = place else {
        return false;
    };
    let follow: Vec<Follow> = follow.iter().map(|f| f.elem.clone()).collect();
    let Some((Follow::Field(kind, name), before)) = follow.split_last() else {
        return false;
    };
    if super::procs::is_builtin_const_var(compiler, name.as_str()) {
        return true;
    }
    if *kind == dreammaker::ast::PropertyAccessKind::SafeColon {
        return false;
    }
    let (ty, after) = place_start(compiler, term);
    let receiver = chain_type(compiler, ty, after, before);
    matches!(
        super::procs::field_of(compiler, receiver, name.to_string()),
        Field::Constant(_)
    )
}

fn scoped_constant(compiler: &Compiler, place: &Expression) -> Option<String> {
    let Expression::Base { term, follow } = place else {
        return None;
    };
    let mut follow: Vec<Follow> = follow.iter().map(|f| f.elem.clone()).collect();
    if matches!(follow.last(), Some(Follow::Unary(UnaryOp::Dereference))) {
        follow.pop();
    }
    let (ty, after) = place_start(compiler, term);
    let (name, decl) = last_member(compiler, ty, &follow, false, after)?;
    let constant = super::procs::is_builtin_const_var(compiler, name.as_str())
        || super::procs::is_builtin_const_decl(decl.get());
    constant.then(|| name.to_string())
}

fn last_member<'a, 'f>(
    compiler: &Compiler<'a>,
    ty: Option<dreammaker::objtree::TypeRef<'a>>,
    follow: &'f [Follow],
    indexed: bool,
    after: super::procs::After,
) -> Option<(
    &'f dreammaker::ast::Ident,
    dreammaker::objtree::VarDeclarationRef<'a>,
)> {
    if matches!(
        follow.last(),
        Some(Follow::Index(dreammaker::ast::ListAccessKind::Safe, _))
    ) {
        return None;
    }
    let follow = &follow[..follow.len().checked_sub(indexed as usize)?];
    let (mut ty, mut after, mut decl) = (ty, after, None);
    for f in follow {
        match f {
            Follow::Field(kind, name) => {
                let found = super::procs::field_var(compiler, ty, *kind, name.as_str(), after)?;
                ty = super::procs::declared_type(compiler, &found.get().var_type);
                decl = Some((name, found));
                after = super::procs::After::Typed;
            }
            Follow::Index(..) => {
                (ty, after, decl) = (None, super::procs::After::Index, None);
            }
            Follow::Call(access, name, _) => {
                (ty, after) = super::procs::call_result(compiler, ty, *access, name.as_str());
                decl = None;
            }
            Follow::StaticField(name) => {
                let found = super::procs::scope_var(compiler, ty, name.as_str())?;
                ty = super::procs::declared_type(compiler, &found.get().var_type);
                decl = Some((name, found));
                after = super::procs::After::Typed;
            }
            _ => return None,
        }
    }
    decl
}

fn emit_safe_loop_store(
    compiler: &mut Compiler,
    place: &Expression,
    split: (Expression, SafeChain),
) -> Result<(), CompileError> {
    let assignment = Expression::AssignOp {
        op: AssignOp::Assign,
        lhs: Box::new(place.clone()),
        rhs: Box::new(Expression::from(Term::Null)),
    };
    compiler.speculate(|compiler, _| emit_expr_statement(compiler, &assignment))?;
    if split.1.deref {
        let store = |var: Variable| vec![Instruction::SetVar(var)];
        emit_safe_write(compiler, place, None, SafeWrite::Change(&store), false)?;
    } else {
        emit_safe_store(compiler, place, split)?;
    }
    compiler.cache = None;
    Ok(())
}

fn emit_safe_clear(
    compiler: &mut Compiler,
    place: &Expression,
    split: (Expression, SafeChain),
) -> Result<(), CompileError> {
    let chain = &split.1;
    let static_var = static_place(compiler, place, chain.index.is_some());
    let writable = static_var
        .as_ref()
        .is_none_or(|var| compiler.is_writable(var));
    let clears = chain.index.is_some()
        || match chain.last.last() {
            Some(Follow::Field(..)) => writable && !ends_at_constant_field(compiler, place),
            Some(Follow::StaticField(_)) => writable && static_var.is_some(),
            _ => false,
        };
    if !clears {
        return Ok(());
    }
    compiler.emit_ins(Instruction::PushVal(Value::Null));
    emit_safe_store(compiler, place, split)
}

fn emit_safe_store(
    compiler: &mut Compiler,
    place: &Expression,
    (base, chain): (Expression, SafeChain),
) -> Result<(), CompileError> {
    let static_var = static_place(compiler, place, chain.index.is_some());
    let (computed, fields) = chain.computed();
    let plain = chain.fields().is_some();
    let SafeChain {
        segments,
        last,
        index,
        untyped,
        ..
    } = chain;
    emit_value(compiler, &base)?;
    let start = safe_start(compiler, &base);
    let (ends, (ty, after)) = emit_safe_segments(
        compiler,
        segments,
        &untyped,
        start,
        Instruction::SetCachePopJmpIfNull,
    )?;
    let end = compiler.new_label();
    compiler.emit_ins(Instruction::SetCachePopJmpIfNull(Label::Named(end.clone())));
    match (index, plain) {
        (None, true) => {
            let var = static_var.unwrap_or_else(|| fields_var(compiler, ty, after, &fields));
            compiler.emit_ins(Instruction::SetVar(var));
        }
        (Some(index), _) => {
            compiler.emit_ins(Instruction::PushCache);
            let kind = super::follow::emit_from_cache(compiler, last, ty, after)?;
            compiler.emit_move_to_stack(kind)?;
            emit_value(compiler, &index)?;
            compiler.emit_ins(Instruction::ListSet);
            compiler.emit_ins(Instruction::PopCache);
        }
        (None, false) if fields.is_empty() => {
            compiler.emit_ins(Instruction::PushCache);
            compiler.emit_ins(Instruction::PopCache);
            compiler.emit_ins(Instruction::SetVar(static_var.expect("a static")));
        }
        (None, false) => {
            compiler.emit_ins(Instruction::PushCache);
            let (field_ty, field_after) = chain_type(compiler, ty, after, &computed);
            let kind = super::follow::emit_from_cache(compiler, computed, ty, after)?;
            compiler.emit_move_to_stack(kind)?;
            compiler.emit_ins(Instruction::SetVar(Variable::Cache));
            let var =
                static_var.unwrap_or_else(|| fields_var(compiler, field_ty, field_after, &fields));
            compiler.emit_ins(Instruction::SetVar(var));
            compiler.emit_ins(Instruction::PopCache);
        }
    }
    compiler.emit_label(end);
    for end in ends.into_iter().rev() {
        compiler.emit_ins(Instruction::PopCache);
        compiler.emit_label(end);
    }
    Ok(())
}

pub(super) fn emit_safe_write(
    compiler: &mut Compiler,
    place: &Expression,
    value: Option<&Expression>,
    write: SafeWrite,
    value_form: bool,
) -> Result<bool, CompileError> {
    let Some((base, chain)) = safe_place(place) else {
        return Ok(false);
    };
    if !chain.writable(&write) {
        return Ok(false);
    }
    let static_var = static_place(compiler, place, chain.index.is_some());
    let scoped_variable_target = chain.index.is_none()
        && static_var.is_none()
        && matches!(chain.last.last(), Some(Follow::StaticField(_)));
    if write.assigns_into() && (chain.has_segment_with_several_calls() || scoped_variable_target) {
        return Err(CompileError::ExpectedLValue);
    }
    if scoped_variable_target && !declares_scoped_variable(compiler, place) {
        return Err(CompileError::ExpectedLValue);
    }
    if let Some(name) = scoped_variable_target
        .then(|| scoped_constant(compiler, place))
        .flatten()
    {
        return Err(CompileError::ConstantWrite(name));
    }
    emit_value(compiler, &base)?;
    let start = safe_start(compiler, &base);
    emit_safe_chain_write(compiler, chain, start, static_var, value, write, value_form)?;
    Ok(true)
}

pub(super) fn emit_safe_assign_into(
    compiler: &mut Compiler,
    place: &Expression,
    value: &Expression,
    value_form: bool,
) -> Result<bool, CompileError> {
    let Some((base, chain)) = safe_place(place) else {
        return Ok(false);
    };
    if chain.deref || !chain.writable(&SafeWrite::Change(&|_| vec![])) {
        return Ok(false);
    }
    if let (None, Some(Follow::Field(_, name))) = (&chain.index, chain.last.last()) {
        if super::procs::is_builtin_const_var(compiler, name.as_str()) {
            return Err(CompileError::ConstantWrite(name.to_string()));
        }
    }
    let static_var = static_place(compiler, place, chain.index.is_some());
    if chain.index.is_none()
        && static_var.is_none()
        && matches!(chain.last.last(), Some(Follow::StaticField(_)))
    {
        if !declares_scoped_variable(compiler, place) {
            return Err(CompileError::ExpectedLValue);
        }
        if let Some(name) = scoped_constant(compiler, place) {
            return Err(CompileError::ConstantWrite(name));
        }
    }
    let mut at = safe_start(compiler, &base);
    emit_value(compiler, value)?;
    emit_value(compiler, &base)?;
    compiler.emit_ins(Instruction::SetVar(Variable::Cache));
    let mut receivers = SavedReceivers::default();
    let mut untyped = chain.untyped.iter();
    for segment in chain.segments.iter().cloned() {
        if untyped.next() == Some(&true) {
            at.0 = None;
        }
        let next = chain_type(compiler, at.0, at.1, &segment);
        receivers.emit(compiler, segment, None, at)?;
        at = next;
    }
    if untyped.next() == Some(&true) {
        at.0 = None;
    }
    let var = match &chain.index {
        Some(index) => {
            receivers.emit(compiler, chain.last, Some(index), at)?;
            Variable::CacheIndex
        }
        None => {
            let (mut computed, fields) = chain.computed();
            let static_target =
                fields.is_empty() && matches!(computed.last(), Some(Follow::StaticField(_)));
            let var = if static_target {
                match (static_var, computed.pop()) {
                    (Some(var), _) => var,
                    (None, Some(Follow::StaticField(name))) => {
                        super::follow::warn_scoped_variable_update(compiler);
                        Variable::Field(crate::operands::DMString(name.as_str().into()))
                    }
                    _ => return Err(CompileError::ExpectedLValue),
                }
            } else {
                match static_var {
                    Some(var) => var,
                    None => {
                        let (ty, after) = chain_type(compiler, at.0, at.1, &computed);
                        check_written_fields(compiler, ty, after, &fields, true)?;
                        fields_var(compiler, ty, after, &fields)
                    }
                }
            };
            if !computed.is_empty() {
                receivers.emit(compiler, computed, None, at)?;
            }
            var
        }
    };
    let restores = std::iter::repeat_n(Instruction::PopCache, receivers.saved);
    let mut write = vec![Instruction::AssignInto(var.clone())];
    if value_form {
        write.push(Instruction::PushEval);
    }
    if receivers.moved_after_save && !matches!(var, Variable::Global(_)) {
        compiler.warn_bug(
            Id::ByondSafeAssignIntoTarget,
            SAFE_ASSIGN_INTO_BUG,
            SAFE_ASSIGN_INTO_OURS,
        );
        write.extend(restores);
    } else {
        write.splice(0..0, restores);
    }
    for ins in write {
        compiler.emit_ins(ins);
    }
    Ok(true)
}

#[derive(Default)]
struct SavedReceivers {
    saved: usize,
    moved_after_save: bool,
}

impl SavedReceivers {
    fn emit<'a>(
        &mut self,
        compiler: &mut Compiler<'a>,
        follows: Vec<Follow>,
        index: Option<&Expression>,
        at: ChainStart<'a>,
    ) -> Result<(), CompileError> {
        let call = matches!(follows.split_last(), Some((Follow::Call(..), receiver))
            if receiver.iter().all(|f| matches!(f, Follow::Field(..))));
        let moves = !follows.is_empty();
        compiler.emit_ins(Instruction::PushCache);
        if !call {
            self.saved += 1;
        }
        self.moved_after_save |= self.saved > 0 && moves;
        let start = compiler.nodes.len();
        let kind = super::follow::emit_from_cache(compiler, follows, at.0, at.1)?;
        compiler.emit_move_to_stack(kind)?;
        if call {
            let restore = compiler.nodes[start..]
                .iter()
                .rposition(|n| matches!(n, Node::Instruction(Instruction::Call(..), _)))
                .map_or(compiler.nodes.len(), |at| start + at);
            compiler
                .nodes
                .insert(restore, Node::Instruction(Instruction::PopCache, ()));
        }
        if let Some(index) = index {
            emit_value(compiler, index)?;
            compiler.emit_ins(Instruction::SetVar(Variable::CacheKey));
        }
        compiler.emit_ins(Instruction::SetVar(Variable::Cache));
        Ok(())
    }
}

fn emit_expr_statement(compiler: &mut Compiler, expr: &Expression) -> Result<(), CompileError> {
    if matches!(expr, Expression::Base { term, follow }
        if follow.is_empty() && matches!(&term.elem, Term::Prefab(p) if p.vars.is_empty()))
    {
        return Ok(());
    }
    if let Expression::Base { term, follow } = strip_parens(expr) {
        let plain = matches!(term.elem, Term::Ident(_) | Term::Null)
            && follow.iter().all(|f| {
                matches!(
                    f.elem,
                    Follow::Field(
                        dreammaker::ast::PropertyAccessKind::Dot
                            | dreammaker::ast::PropertyAccessKind::Colon,
                        _
                    )
                )
            });
        if plain {
            return Ok(());
        }
    }
    let read = |var: Variable| vec![Instruction::GetVar(var), Instruction::Pop];
    if safe_place(strip_parens(expr)).is_some_and(|(_, chain)| chain.deref)
        && emit_safe_write(
            compiler,
            strip_parens(expr),
            None,
            SafeWrite::Change(&read),
            false,
        )?
    {
        return Ok(());
    }
    if let Expression::AssignOp { op, lhs, .. } = expr {
        compiler.implicit_type = Some(compiler.assignment_destination(*op, lhs));
    }
    let emitted = emit_expr_statement_inner(compiler, expr);
    compiler.implicit_type = None;
    emitted?;
    let assignment = match strip_parens(expr) {
        Expression::BinaryOp {
            op: dreammaker::ast::BinaryOp::RShift,
            ..
        } => true,
        Expression::AssignOp { lhs, .. } => !matches!(&**lhs, Expression::Base { follow, .. }
            if matches!(follow.last().map(|f| &f.elem), Some(Follow::Index(..)))),
        Expression::Base { follow, .. } => matches!(
            follow.last().map(|f| &f.elem),
            Some(Follow::Unary(
                UnaryOp::PreIncr | UnaryOp::PostIncr | UnaryOp::PreDecr | UnaryOp::PostDecr
            ))
        ),
        _ => false,
    };
    let n = compiler.nodes.len();
    let value_set = n >= 2
        && matches!(
            compiler.nodes[n - 1],
            Node::Instruction(Instruction::Pop, _)
        )
        && matches!(
            compiler.nodes[n - 2],
            Node::Instruction(Instruction::SetVarExpr(_), _)
        );
    if assignment && !value_set {
        compiler.end_assignment_statement();
    }
    Ok(())
}

fn emit_expr_statement_inner(
    compiler: &mut Compiler,
    expr: &Expression,
) -> Result<(), CompileError> {
    match expr {
        Expression::BinaryOp {
            op: dreammaker::ast::BinaryOp::In,
            lhs,
            rhs,
        } if matches!(&**lhs, Expression::AssignOp { .. }) => {
            emit_value(compiler, rhs)?;
            emit_value(compiler, lhs)?;
            compiler.emit_ins(Instruction::IsIn(crate::operands::IsInParams::Value));
            Ok(())
        }

        Expression::AssignOp { op, lhs, rhs }
            if !matches!(op, AssignOp::AndAssign | AssignOp::OrAssign)
                && safe_place(lhs).is_some() =>
        {
            let op = *op;
            if op == AssignOp::AssignInto && emit_safe_assign_into(compiler, lhs, rhs, false)? {
                return Ok(());
            }
            let element = safe_place(lhs).is_some_and(|(_, c)| c.index.is_some());
            let to_field = move |var: Variable| {
                vec![if op == AssignOp::Assign {
                    Instruction::SetVar(var)
                } else {
                    aug_instruction(op, var)
                }]
            };
            let write = if element && op == AssignOp::Assign {
                SafeWrite::Assign
            } else {
                SafeWrite::Change(&to_field)
            };
            if !emit_safe_write(compiler, lhs, Some(rhs), write, false)? {
                return Err(CompileError::ExpectedLValue);
            }
            Ok(())
        }

        Expression::AssignOp {
            op: op @ (AssignOp::OrAssign | AssignOp::AndAssign),
            lhs,
            rhs,
        } if safe_place(lhs).is_some_and(|(_, c)| c.writable(&SafeWrite::Logical { or: true })) => {
            let write = SafeWrite::Logical {
                or: *op == AssignOp::OrAssign,
            };
            emit_safe_write(compiler, lhs, Some(rhs), write, false)?;
            Ok(())
        }

        Expression::AssignOp { op, lhs, rhs }
            if !matches!(op, AssignOp::AndAssign | AssignOp::OrAssign) =>
        {
            emit_value(compiler, rhs)?;
            warn_pointer_index(compiler, lhs);
            compiler.place = *op != AssignOp::Assign;
            let kind = compiler.emit_inner_expr(unparenthesised(lhs))?;
            if *op == AssignOp::Assign {
                if kind == EvalKind::ListRef {
                    compiler.emit_ins(Instruction::ListSet);
                    return Ok(());
                }
                let var = lvalue_var(compiler, kind)?;
                compiler.emit_ins(Instruction::SetVar(var));
                return Ok(());
            }
            let var = lvalue_var(compiler, kind)?;
            compiler.emit_ins(aug_instruction(*op, var));
            Ok(())
        }

        Expression::Base { term, follow }
            if matches!(
                follow.last().map(|f| &f.elem),
                Some(Follow::Unary(
                    UnaryOp::PreIncr | UnaryOp::PostIncr | UnaryOp::PreDecr | UnaryOp::PostDecr
                ))
            ) =>
        {
            let Some(Follow::Unary(op)) = follow.last().map(|f| f.elem.clone()) else {
                unreachable!()
            };
            let inner = unparenthesised(&Expression::Base {
                term: term.clone(),
                follow: follow[..follow.len() - 1].to_vec().into_boxed_slice(),
            });
            let inc = matches!(op, UnaryOp::PreIncr | UnaryOp::PostIncr);
            let step = move |var: Variable| {
                vec![if inc {
                    Instruction::Inc(var)
                } else {
                    Instruction::Dec(var)
                }]
            };
            if emit_safe_write(compiler, &inner, None, SafeWrite::Change(&step), false)? {
                return Ok(());
            }
            compiler.place = true;
            let kind = compiler.emit_inner_expr(inner)?;
            let var = lvalue_var(compiler, kind)?;
            match op {
                UnaryOp::PreIncr | UnaryOp::PostIncr => compiler.emit_ins(Instruction::Inc(var)),
                _ => compiler.emit_ins(Instruction::Dec(var)),
            }
            Ok(())
        }

        Expression::AssignOp {
            op: op @ (AssignOp::OrAssign | AssignOp::AndAssign),
            lhs,
            rhs,
        } => {
            let end = compiler.new_label();
            let jump = |end: &str| {
                if *op == AssignOp::OrAssign {
                    Instruction::Jnz(Label::Named(end.to_owned()))
                } else {
                    Instruction::Jz(Label::Named(end.to_owned()))
                }
            };
            compiler.place = true;
            let kind = compiler.emit_inner_expr((**lhs).clone())?;
            if matches!(kind, EvalKind::ListRef | EvalKind::Field(..)) {
                let field = matches!(kind, EvalKind::Field(..));
                let var = lvalue_var(compiler, kind)?;
                let before = compiler.cache.clone();
                let explicit_src = compiler.explicit_src;
                compiler.emit_ins(Instruction::GetVar(var.clone()));
                if field && compiler.cache.as_ref().is_some_and(|h| h.len() > 1) {
                    compiler.cache = before.clone();
                }
                compiler.emit_ins(Instruction::Test);
                compiler.emit_ins(jump(&end));
                let start = compiler.nodes.len();
                compiler.global_field = false;
                emit_value(compiler, rhs)?;
                keep_cache_across_value(compiler, start, rhs, !field);
                if field {
                    compiler.cache = before;
                    compiler.explicit_src = explicit_src;
                }
                compiler.emit_ins(Instruction::SetVar(var));
                compiler.emit_label(end);
                return Ok(());
            }
            let var = lvalue_var(compiler, kind)?;
            let before = compiler.cache.clone();
            compiler.emit_ins(Instruction::GetVar(var.clone()));
            if super::unary::is_dereference(&var) {
                compiler.cache = before;
            }
            compiler.emit_ins(Instruction::Test);
            compiler.emit_ins(jump(&end));
            compiler.end_assignment_statement();
            let held = super::follow::holds_scoped_static(compiler, lhs)
                || matches!(var, Variable::SetCache(..)) && super::unary::is_dereference(&var);
            if held {
                compiler.global_field = false;
            }
            let start = compiler.nodes.len();
            emit_value(compiler, rhs)?;
            if held {
                keep_cache_across_value(compiler, start, rhs, false);
            }
            compiler.emit_ins(Instruction::SetVar(var));
            compiler.emit_label(end);
            Ok(())
        }

        Expression::BinaryOp {
            op: dreammaker::ast::BinaryOp::LShift,
            lhs,
            rhs,
        } => emit_output(compiler, lhs, rhs),

        Expression::BinaryOp {
            op: dreammaker::ast::BinaryOp::RShift,
            lhs,
            rhs,
        } => emit_input(compiler, lhs, rhs),

        Expression::Base { term, follow }
            if follow.is_empty()
                && matches!(&term.elem, Term::Call(name, _) if name.as_str() == "animate") =>
        {
            if let Some(end) = compiler.named_call_end(expr) {
                compiler.read_on(end);
            }
            let Term::Call(name, args) = &term.elem else {
                unreachable!()
            };
            if !super::builtin_procs::emit_statement_builtin(compiler, name.as_str(), args)? {
                emit_value(compiler, expr)?;
            }
            Ok(())
        }

        Expression::Base { term, follow }
            if follow.is_empty()
                && matches!(&term.elem, Term::Call(name, args)
                    if super::builtin_procs::emit_statement_builtin(compiler, name.as_str(), args)?) =>
        {
            Ok(())
        }

        other => {
            let parenthesized = matches!(other, Expression::Base { term, follow }
                if follow.is_empty() && matches!(term.elem, Term::Expr(_)));
            compiler.value_discarded = !parenthesized;
            let kind = compiler.emit_expr_or_flag(other.clone())?;
            if kind == (EvalKind::Flag { after_pop: false }) {
                return Ok(());
            }
            compiler.emit_move_to_stack(kind)?;
            if !matches!(
                compiler.nodes.last(),
                Some(Node::Instruction(Instruction::Missile, _))
            ) {
                compiler.emit_ins(Instruction::Pop);
            }
            Ok(())
        }
    }
}

fn emit_io_target(compiler: &mut Compiler, target: &Expression) -> Result<(), CompileError> {
    if let Expression::Base { term, follow } = target {
        if let Some(Follow::Index(dreammaker::ast::ListAccessKind::Normal, key)) =
            follow.last().map(|f| &f.elem)
        {
            let base = Expression::Base {
                term: term.clone(),
                follow: follow[..follow.len() - 1].to_vec().into_boxed_slice(),
            };
            emit_value(compiler, &base)?;
            emit_value(compiler, key)?;
            compiler.emit_ins(Instruction::Index);
            return Ok(());
        }
    }
    emit_value(compiler, target)
}

fn emit_input(
    compiler: &mut Compiler,
    source: &Expression,
    place: &Expression,
) -> Result<(), CompileError> {
    emit_io_target(compiler, source)?;
    compiler.emit_ins(Instruction::Read);
    let kind = compiler.emit_inner_expr(strip_parens(place).clone())?;
    if kind == EvalKind::ListRef {
        compiler.emit_ins(Instruction::ListSet);
    } else {
        let var = lvalue_var(compiler, kind)?;
        compiler.emit_ins(Instruction::SetVar(var));
    }
    Ok(())
}

fn emit_output(
    compiler: &mut Compiler,
    target: &Expression,
    value: &Expression,
) -> Result<(), CompileError> {
    emit_io_target(compiler, target)?;
    if let Expression::Base { term, follow } = strip_parens(value) {
        if follow.is_empty() {
            match &term.elem {
                Term::Call(name, args) => {
                    let n = args.len();
                    let ins = match (name.as_str(), n) {
                        ("browse", 1) => Some(Instruction::Browse),
                        ("browse", 2) => Some(Instruction::BrowseOpt),
                        ("browse_rsc", 1 | 2) => Some(Instruction::BrowseRsc),
                        ("output", 2) => Some(Instruction::WinOutput),
                        ("link", 1) => Some(Instruction::Link),
                        ("ftp", 1 | 2) => Some(Instruction::OutputFtp),
                        ("run", 1) => Some(Instruction::OutputRun),
                        ("load_resource", _) => Some(Instruction::LoadResource(n as u32 + 1)),
                        _ => None,
                    };
                    if let Some(ins) = ins {
                        for arg in args.iter() {
                            emit_value(compiler, arg)?;
                        }
                        let pad = match (name.as_str(), n) {
                            ("ftp", 1) | ("browse_rsc", 1) => 1,
                            _ => 0,
                        };
                        for _ in 0..pad {
                            compiler.emit_ins(Instruction::PushVal(Value::Null));
                        }
                        compiler.emit_ins(ins);
                        return Ok(());
                    }
                }
                Term::InterpString(..) => {
                    emit_value(compiler, value)?;
                    if let Some(Node::Instruction(Instruction::Format(pattern, count), _)) =
                        compiler.nodes.last().cloned()
                    {
                        compiler.nodes.pop();
                        compiler.emit_ins(Instruction::OutputFormat(pattern, count));
                        return Ok(());
                    }
                    compiler.emit_ins(Instruction::Output);
                    return Ok(());
                }
                _ => {}
            }
        }
    }
    emit_value(compiler, value)?;
    compiler.emit_ins(Instruction::Output);
    Ok(())
}

pub(super) fn aug_instruction(op: AssignOp, var: Variable) -> Instruction {
    match op {
        AssignOp::AddAssign => Instruction::AugAdd(var),
        AssignOp::SubAssign => Instruction::AugSub(var),
        AssignOp::MulAssign => Instruction::AugMul(var),
        AssignOp::DivAssign => Instruction::AugDiv(var),
        AssignOp::ModAssign => Instruction::AugMod(var),
        AssignOp::FloatModAssign => Instruction::AugFloatMod(var),
        AssignOp::AssignInto => Instruction::AssignInto(var),
        AssignOp::BitAndAssign => Instruction::AugBand(var),
        AssignOp::BitOrAssign => Instruction::AugBor(var),
        AssignOp::BitXorAssign => Instruction::AugXor(var),
        AssignOp::LShiftAssign => Instruction::AugLShift(var),
        AssignOp::RShiftAssign => Instruction::AugRShift(var),
        AssignOp::Assign | AssignOp::AndAssign | AssignOp::OrAssign => unreachable!(),
    }
}

fn keep_tested_place(compiler: &mut Compiler, start: usize, var: &Variable) -> Variable {
    let saves = saves_cache(compiler, start);
    let value = &compiler.nodes[start..];
    let touches = |f: fn(&Instruction) -> bool| {
        value
            .iter()
            .any(|n| matches!(n, Node::Instruction(i, _) if f(i)))
    };
    let key = *var == Variable::CacheIndex && touches(touches_cache_key);
    if saves {
        if key {
            compiler
                .nodes
                .insert(start, Node::Instruction(Instruction::PushCacheKey, ()));
        }
        compiler
            .nodes
            .insert(start, Node::Instruction(Instruction::PushCache, ()));
        if key {
            compiler.emit_ins(Instruction::PopCacheKey);
        }
        compiler.emit_ins(Instruction::PopCache);
    }
    let mut last = var;
    while let Variable::SetCache(_, rest) = last {
        last = rest;
    }
    last.clone()
}

fn touches_cache_key(ins: &Instruction) -> bool {
    fn uses(var: &Variable) -> bool {
        match var {
            Variable::CacheKey | Variable::CacheIndex => true,
            Variable::SetCache(a, b) => uses(a) || uses(b),
            Variable::Initial(v)
            | Variable::IsSaved(v)
            | Variable::PtrRef(v)
            | Variable::PtrDeref(v) => uses(v),
            _ => false,
        }
    }
    let mut ins = ins.clone();
    matches!(ins, Instruction::PushCacheKey | Instruction::PopCacheKey)
        || super::procs::var_operand(&mut ins).is_some_and(|v| uses(v))
}

pub(super) fn emit_safe_logical_assign(
    compiler: &mut Compiler,
    place: &Expression,
    rhs: &Expression,
    or: bool,
) -> Result<bool, CompileError> {
    let Some((base, chain)) = safe_place(place) else {
        return Ok(false);
    };
    let Some(fields) = chain.fields() else {
        return Ok(false);
    };
    if !chain.segments.is_empty() || chain.index.is_some() || fields.is_empty() || chain.deref {
        return Ok(false);
    }
    if !compiler.byond.keeps_safe_logical_null_tests() {
        compiler.warn_bug(
            Id::ByondSafeLogicalAssign,
            SAFE_LOGICAL_BUG,
            ", whereas dmasm keeps the `null` checks",
        );
    }
    let static_var = static_place(compiler, place, false);
    emit_value(compiler, &base)?;
    let var = match static_var {
        Some(var) => var,
        None => {
            let (ty, after) = safe_start(compiler, &base);
            check_written_fields(compiler, ty, after, &chain.last, true)?;
            fields_var(compiler, ty, after, &chain.last)
        }
    };
    let end = compiler.new_label();
    compiler.emit_ins(Instruction::SetCacheJmpIfNull(Label::Named(end.clone())));
    compiler.emit_ins(Instruction::PushCache);
    compiler.emit_ins(Instruction::PopCache);
    compiler.emit_ins(Instruction::GetVar(var.clone()));
    compiler.emit_ins(if or {
        Instruction::JmpOr(Label::Named(end.clone()))
    } else {
        Instruction::JmpAnd(Label::Named(end.clone()))
    });
    let start = compiler.nodes.len();
    emit_value(compiler, rhs)?;
    let written = keep_tested_place(compiler, start, &var);
    compiler.emit_ins(Instruction::SetVarExpr(written));
    super::known_bugs::safe_logical_write(compiler, &var);
    compiler.emit_label(end);
    Ok(true)
}

fn path_division(default: &Expression) -> bool {
    let Expression::BinaryOp {
        op: dreammaker::ast::BinaryOp::Div,
        lhs,
        rhs,
    } = strip_parens(default)
    else {
        return false;
    };
    let name_chain = matches!(&**lhs, Expression::Base { term, follow }
        if matches!(term.elem, Term::Ident(_))
            && follow.iter().all(|f| matches!(f.elem, Follow::Field(dreammaker::ast::PropertyAccessKind::Dot, _))));
    let number = matches!(&**rhs, Expression::Base { term, follow }
        if matches!(term.elem, Term::Int(_) | Term::Float(_))
            && follow.iter().all(|f| matches!(f.elem, Follow::Unary(UnaryOp::Neg))));
    name_chain && number
}

fn warn_list_from_cache(compiler: &Compiler) {
    let since = compiler
        .nodes
        .iter()
        .rposition(|n| matches!(n, Node::Instruction(Instruction::PushCache, _)))
        .map_or(0, |i| i + 1);
    if compiler.nodes[since..]
        .iter()
        .any(|n| matches!(n, Node::Instruction(i, _) if super::procs::touches_cache(i)))
    {
        compiler.warn_bug(
            Id::ByondSafeListFromCache,
            "compound assignment to a list element after `?.`: before 516.1685, DreamMaker's compiled code resolves the list from the right-hand side's cached value",
            ", and dmasm reproduces this behavior",
        );
    }
}

const LOOP_PLACE_CODE_BUG: &str = "computed target in a range loop, or in the value of a key-value loop before 516.1670 (`for (l[1] = 1 to 3)`, `for (k, f().y in L)`): DreamMaker omits evaluating the target, so the loop stores into whatever the cache last held";
const LOOP_PLACE_CODE_OURS: &str = ", and dmasm reproduces this behavior";
const SAFE_RANGE_ASSIGN_BUG: &str = "range loop written with `=` and a safe-access variable (`for (a?.y = 1 to 3)`): DreamMaker omits the entire loop";
const OMITTED_TOO: &str = ", and dmasm omits it too";
const SIZED_LIST_LEFT_BUG: &str = "`var/L[n] = x` inside a range loop (`for (i in 1 to 3)`): DreamMaker leaves the sized list on the stack, ending the loop after its first iteration";
const STEP_ASSIGNMENT_BUG: &str = "assignment in a range loop's `step` (`for (i = 1 to 3 step s = 2)`): DreamMaker omits the entire loop";
const STEP_SUFFIX_BUG: &str = "range loop `step` ending in an index, `++`, or `--` on a variable or field (`step l[2]`, `step s++`): DreamMaker drops the suffix and steps by the preceding value";
const STEP_CALL_CRASHES: &str = "proc call as a range loop's `step` (`step a.g()`, `step ..()`): DreamMaker compiles it as a proc read that crashes DreamDaemon";

pub(super) const POINTER_INDEX_BUG: &str =
    "`*p[i]`: from 516.1668, DreamMaker omits the index, causing a \"bad index\" error on a list \
     of pointers";
pub(super) const POINTER_INDEX_OURS: &str = ", whereas dmasm dereferences the indexed element";

pub(super) const SAFE_RECEIVER_BUG: &str =
    "`?.` chain continuing after a call or list access (`a?.f(b.x).v = b.y`): DreamMaker uses the \
     receiver left by the arguments or assigned value (`b`)";
pub(super) const SAFE_RECEIVER_OURS: &str = ", whereas dmasm uses `a`";

const SAFE_ASSIGN_INTO_BUG: &str = "`:=` through a safe chain (such as `a?.o?.x := 1` or `a?.g()?.o?.x := 1`): DreamMaker writes to an earlier object in the chain (`a.x` or `a.g().x`)";
const SAFE_ASSIGN_INTO_OURS: &str =
    ", whereas dmasm writes the target in the source (`a.o.x` or `a.g().o.x`)";

const SAFE_LOGICAL_BUG: &str =
    "`?.` in `||=` or `&&=`: before 516.1673, DreamMaker omits the `null` checks (causing a \
     runtime error on `null`, or accessing the first object's variable when two `?.` operators are \
     chained)";

pub(super) fn warn_pointer_index(compiler: &Compiler, place: &Expression) {
    if let Expression::Base { follow, .. } = strip_parens(place) {
        if compiler.byond.drops_pointer_index()
            && follow.iter().any(|f| matches!(f.elem, Follow::Index(..)))
            && follow
                .iter()
                .any(|f| matches!(f.elem, Follow::Unary(UnaryOp::Dereference)))
        {
            compiler.warn_bug(
                Id::ByondPointerIndexDropped,
                POINTER_INDEX_BUG,
                POINTER_INDEX_OURS,
            );
        }
    }
}
