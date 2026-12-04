use dreammaker::ast::{Expression, Follow, Term, UnaryOp};

use crate::{
    compiler::{is_variable, CompileError, Compiler, EvalKind},
    operands::Variable,
    Instruction,
};

pub(super) fn emit(
    compiler: &mut Compiler,
    unary: Vec<UnaryOp>,
    kind: EvalKind,
) -> Result<EvalKind, CompileError> {
    let mut kind = kind;
    for op in unary.into_iter().rev() {
        kind = emit_single(compiler, op, kind)?;
    }

    Ok(kind)
}

fn emit_single(
    compiler: &mut Compiler,
    op: UnaryOp,
    kind: EvalKind,
) -> Result<EvalKind, CompileError> {
    let mut return_kind = EvalKind::Stack;
    match op {
        UnaryOp::Neg | UnaryOp::Not | UnaryOp::BitNot => {
            compiler.emit_move_to_stack(kind)?;

            match op {
                UnaryOp::Neg => compiler.emit_ins(Instruction::UnaryNeg),
                UnaryOp::Not => compiler.emit_ins(Instruction::Not),
                UnaryOp::BitNot => compiler.emit_ins(Instruction::Bnot),
                _ => unreachable!(),
            }
        }

        UnaryOp::PreIncr
        | UnaryOp::PostIncr
        | UnaryOp::PreDecr
        | UnaryOp::PostDecr
        | UnaryOp::Reference
        | UnaryOp::Dereference => {
            let var = match kind {
                EvalKind::Stack if op == UnaryOp::Dereference => {
                    compiler.emit_ins(Instruction::SetVar(Variable::CacheKey));
                    Variable::CacheKey
                }

                EvalKind::Var(var) if compiler.is_writable(&var) => var,

                EvalKind::Var(var) if op == UnaryOp::Dereference && !is_variable(&var) => {
                    compiler.emit_ins(Instruction::GetVar(var));
                    compiler.emit_ins(Instruction::SetVar(Variable::CacheKey));
                    Variable::CacheKey
                }

                EvalKind::Field(builder, field) if compiler.is_writable_field(&field) => {
                    let var = builder.get_field(field);
                    if op == UnaryOp::Dereference
                        && compiler.byond.derefs_computed_place_value()
                        && super::follow::receiver_in_cache(&var)
                    {
                        compiler.emit_ins(Instruction::GetVar(var));
                        compiler.emit_ins(Instruction::SetVar(Variable::CacheKey));
                        Variable::CacheKey
                    } else {
                        var
                    }
                }

                EvalKind::ListRef => {
                    if op == UnaryOp::Dereference && compiler.byond.drops_pointer_index() {
                        compiler.warn_bug(
                            crate::diagnostic::Id::ByondPointerIndexDropped,
                            super::statements::POINTER_INDEX_BUG,
                            super::statements::POINTER_INDEX_OURS,
                        );
                    }
                    compiler.emit_ins(Instruction::SetVar(Variable::CacheKey));
                    compiler.emit_ins(Instruction::SetVar(Variable::Cache));
                    Variable::CacheIndex
                }

                _ => return Err(CompileError::ExpectedLValue),
            };

            match op {
                UnaryOp::PreIncr => compiler.emit_ins(Instruction::PreInc(var)),
                UnaryOp::PostIncr => compiler.emit_ins(Instruction::PostInc(var)),
                UnaryOp::PreDecr => compiler.emit_ins(Instruction::PreDec(var)),
                UnaryOp::PostDecr => compiler.emit_ins(Instruction::PostDec(var)),
                UnaryOp::Reference => {
                    return_kind = EvalKind::Var(at_last_field(var, Variable::PtrRef))
                }
                UnaryOp::Dereference => {
                    return_kind = EvalKind::Var(at_last_field(var, Variable::PtrDeref))
                }
                _ => unreachable!(),
            }
        }
    }

    Ok(return_kind)
}

pub(super) fn warn_made_pointer(compiler: &Compiler, term: &Term, follow: &[Follow]) {
    if compiler.byond.derefs_made_pointer() {
        return;
    }
    let derefs_reference = follow.iter().enumerate().any(|(i, f)| {
        matches!(f, Follow::Unary(UnaryOp::Dereference))
            && match i {
                0 => ends_with_reference(term),
                _ => matches!(follow[i - 1], Follow::Unary(UnaryOp::Reference)),
            }
    });
    if derefs_reference {
        compiler.warn_bug(
            crate::diagnostic::Id::ByondDerefOfReference,
            "`*(&x)`: before 516.1668, DreamMaker compiles this as `*x`, causing a \"bad pointer\" \
             error unless `x` holds a pointer",
            ", whereas dmasm reads `x`",
        );
    }
}

fn ends_with_reference(term: &Term) -> bool {
    let Term::Expr(inner) = term else {
        return false;
    };
    match &**inner {
        Expression::Base { term, follow } => match follow.last() {
            Some(f) => matches!(f.elem, Follow::Unary(UnaryOp::Reference)),
            None => ends_with_reference(&term.elem),
        },
        _ => false,
    }
}

fn at_last_field(var: Variable, modifier: fn(Box<Variable>) -> Variable) -> Variable {
    match var {
        Variable::SetCache(holder, field) => {
            Variable::SetCache(holder, Box::new(at_last_field(*field, modifier)))
        }
        var => modifier(Box::new(var)),
    }
}

pub(super) fn is_dereference(var: &Variable) -> bool {
    match var {
        Variable::SetCache(_, field) => is_dereference(field),
        var => matches!(var, Variable::PtrDeref(_)),
    }
}
