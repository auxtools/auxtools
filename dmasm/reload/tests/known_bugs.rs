use dmasm_compiler::diagnostic::Id;
use dmasm_compiler::ByondVersion;
use dmasm_reload::reload::{KnownBug, KnownBugs, Snapshot};

const CODE: &str = "\
/datum/num/proc/operator<<=(b)
\treturn src
/datum/num/proc/operator~=(b)
\treturn 1
/datum/num/proc/operator+(b)
\treturn src
/area/hall/Uncross(atom/movable/mover)
\treturn 0
/turf/floor/Uncross(atom/movable/mover)
\treturn 0
/proc/crash()
\tfor (var/i in 1 to 3)
\t\touter:
\t\t\tdo
\t\t\t\tif (i)
\t\t\t\t\tcontinue outer
\t\t\twhile (0)
/proc/caught(list/a, list/b)
\tfor (var/x in a)
\t\ttry
\t\t\tfor (var/y in b)
\t\t\t\tx += y
\t\tcatch
/proc/fine(list/a, list/b)
\tfor (var/x in a)
\t\tfor (var/y in b)
\t\t\ttry
\t\t\t\tx += y
\t\t\tcatch
/proc/pointers(list/L, p)
\tvar/a = *L[1]
\t*L[2] = a
\ta = max(1, -*L[3])
\ta = (*p)[1]
\treturn \"[*L[4]]\"
/datum/num/proc/weighted(list/a, b = a.len/10)
\treturn pick(1; a, 0; b)
/proc/refused()
\treturn &5
/datum/num/var/n
/datum/num/proc/me(x)
\treturn src
/proc/receiver(datum/num/a, datum/num/b)
\ta?.me().n = b.n
\ta?.me(b.n).n = 1
\ta?.me().n = 1
/datum/num/var/datum/num/next
/proc/rewritten(datum/num/a, b)
\ta?.next.n ||= b
";

fn snapshot(byond: ByondVersion) -> Snapshot {
    let ctx = dreammaker::Context::default();
    byond.read_as(&ctx);
    let pp = dreammaker::Preprocessor::from_buffer(&ctx, "code.dm".into(), CODE);
    let mut parser = dreammaker::Parser::new(&ctx, pp);
    parser.enable_procs();
    let tree = parser.parse_object_tree();
    assert!(ctx.errors().is_empty(), "{:?}", ctx.errors());
    let mut snapshot = Snapshot::from_tree(ctx, tree);
    snapshot.set_byond(byond);
    snapshot
}

fn checked(byond: ByondVersion) -> KnownBugs {
    snapshot(byond).known_bugs()
}

fn found(byond: ByondVersion) -> (Vec<(u32, String, String)>, Vec<String>) {
    let found = checked(byond);
    assert!(
        found.bugs.iter().all(|bug| bug.file == "code.dm"),
        "{:?}",
        found.bugs
    );
    assert!(
        found.bugs.iter().all(|bug| !bug.text.contains("dmasm")),
        "{:?}",
        found.bugs
    );
    let bugs = found
        .bugs
        .into_iter()
        .map(|bug| {
            let start = bug.text.split([':', ';']).next().unwrap().to_owned();
            (bug.line.unwrap(), bug.proc.to_string(), start)
        })
        .collect();
    let not_checked = found
        .not_checked
        .into_iter()
        .map(|(proc, file, error)| format!("{proc} ({file}): {error}"))
        .collect();
    (bugs, not_checked)
}

fn row(line: u32, proc: &str, start: &str) -> (u32, String, String) {
    (line, proc.to_owned(), start.to_owned())
}

const LOOPED: &str = "nested list loops separated by `try`";
const CONTINUED: &str =
    "`continue outer` to a labeled `do` ... `while` inside a counted `for` loop crashes the world. \
     Use a plain `continue` or a `while` loop.";
const POINTER: &str = "`*p[i]`";
const RECEIVER: &str = "`?.` chain continuing after a call or list access (`a?.f(b.x).v = b.y`)";
const REWRITTEN: &str =
    "`||=` or `&&=` on a `?.` chain ending in two or more variables (such as `a?.b.c ||= x`)";

#[test]
fn a_codebase_is_checked_by_file_and_line() {
    let (bugs, not_checked) = found(ByondVersion::new(516, 1688));
    assert_eq!(
        bugs,
        [
            row(1, "/datum/num/operator<<=", "`operator<<=`"),
            row(3, "/datum/num/operator~=", "`operator~=`"),
            row(7, "/area/hall/Uncross", "`Uncross()` on an `/area`"),
            row(16, "/crash", CONTINUED),
            row(21, "/caught", LOOPED),
            row(31, "/pointers", POINTER),
            row(32, "/pointers", POINTER),
            row(33, "/pointers", POINTER),
            row(35, "/pointers", POINTER),
            row(
                36,
                "/datum/num/weighted",
                "default for parameter `b` divides a variable by a number"
            ),
            row(
                37,
                "/datum/num/weighted",
                "`pick()` ends with a zero-weight entry, for which DreamMaker generates a jump out of the proc"
            ),
            row(44, "/receiver", RECEIVER),
            row(45, "/receiver", RECEIVER),
            row(49, "/rewritten", REWRITTEN),
        ]
    );
    assert_eq!(not_checked.len(), 1, "{:?}", not_checked);
    assert!(
        not_checked[0].starts_with("/refused (code.dm): "),
        "{:?}",
        not_checked
    );
}

#[test]
fn a_proc_not_checked_is_described_by_the_caller() {
    let found = snapshot(ByondVersion::new(516, 1689))
        .known_bugs_describing(|error| format!("{:?}", error.id));
    let described: Vec<_> = found
        .not_checked
        .iter()
        .map(|(proc, _, why)| (proc.to_string(), why.as_str()))
        .collect();
    assert_eq!(described, [("/refused".to_owned(), "ExpectedLValue")]);
}

#[test]
fn only_the_bugs_of_the_build_are_found() {
    let (bugs, _) = found(ByondVersion::new(516, 1690));
    assert_eq!(
        bugs,
        [
            row(7, "/area/hall/Uncross", "`Uncross()` on an `/area`"),
            row(31, "/pointers", POINTER),
            row(32, "/pointers", POINTER),
            row(33, "/pointers", POINTER),
            row(35, "/pointers", POINTER),
            row(45, "/receiver", RECEIVER),
            row(49, "/rewritten", REWRITTEN),
        ]
    );
    let (bugs, _) = found(ByondVersion::new(516, 1689));
    assert_eq!(
        bugs,
        [
            row(1, "/datum/num/operator<<=", "`operator<<=`"),
            row(7, "/area/hall/Uncross", "`Uncross()` on an `/area`"),
            row(16, "/crash", CONTINUED),
            row(21, "/caught", LOOPED),
            row(31, "/pointers", POINTER),
            row(32, "/pointers", POINTER),
            row(33, "/pointers", POINTER),
            row(35, "/pointers", POINTER),
            row(
                36,
                "/datum/num/weighted",
                "default for parameter `b` divides a variable by a number"
            ),
            row(44, "/receiver", RECEIVER),
            row(45, "/receiver", RECEIVER),
            row(49, "/rewritten", REWRITTEN),
        ]
    );
    let (bugs, _) = found(ByondVersion::new(515, 1647));
    assert_eq!(
        bugs,
        [
            row(1, "/datum/num/operator<<=", "`operator<<=`"),
            row(16, "/crash", CONTINUED),
            row(21, "/caught", LOOPED),
            row(
                36,
                "/datum/num/weighted",
                "default for parameter `b` divides a variable by a number"
            ),
            row(
                37,
                "/datum/num/weighted",
                "`pick()` ends with a zero-weight entry, for which DreamMaker generates a jump out of the proc"
            ),
            row(44, "/receiver", RECEIVER),
            row(45, "/receiver", RECEIVER),
            row(49, "/rewritten", "`?.` in `||=` or `&&=`"),
            row(49, "/rewritten", REWRITTEN),
        ]
    );
}

#[test]
fn findings_have_their_bugs_ids() {
    let ids: Vec<Id> = checked(ByondVersion::new(516, 1688))
        .bugs
        .iter()
        .map(|bug| bug.id)
        .collect();
    assert_eq!(
        ids,
        [
            Id::ByondShiftAssignDiscarded,
            Id::ByondEquivalenceDiscarded,
            Id::ByondAreaUncross,
            Id::ByondContinueToDoWhile,
            Id::ByondListLoopsAcrossTry,
            Id::ByondPointerIndexDropped,
            Id::ByondPointerIndexDropped,
            Id::ByondPointerIndexDropped,
            Id::ByondPointerIndexDropped,
            Id::ByondDefaultDivisionDropped,
            Id::ByondZeroWeightPick,
            Id::ByondSafeChainReceiver,
            Id::ByondSafeChainReceiver,
            Id::ByondSafeLogicalWrite,
        ]
    );
}

#[test]
fn pre_1668_deref_field_updates_appear_in_known_bugs() {
    let src = "/datum/box\n\tvar/v\n/proc/bump(datum/box/a)\n\t*a.v += 1\n\t(*a.v)++\n\t*a.v ||= 1\n\t*a.v = 2\n";
    let run = |byond: ByondVersion| {
        let ctx = dreammaker::Context::default();
        byond.read_as(&ctx);
        let pp = dreammaker::Preprocessor::from_buffer(&ctx, "box.dm".into(), src);
        let mut parser = dreammaker::Parser::new(&ctx, pp);
        parser.enable_procs();
        let tree = parser.parse_object_tree();
        let mut snapshot = Snapshot::from_tree(ctx, tree);
        snapshot.set_byond(byond);
        snapshot.known_bugs().bugs
    };
    let old = run(ByondVersion::new(516, 1667));
    assert_eq!(old.len(), 3, "{:?}", old);
    assert!(old.iter().all(|b| b.id == Id::ByondDerefUpdateReceiver));
    assert!(old.iter().all(|b| !b.text.contains("dmasm")));
    assert!(run(ByondVersion::new(516, 1668)).is_empty());
}

#[test]
fn safe_chain_unary_hangs_warn_only_on_516_1691() {
    let src = "\
/datum/box
\tvar/v
\tvar/datum/box/o
/datum/box/proc/me() as /datum/box
\treturn src
/proc/hangs(datum/box/a, list/l)
\ta?.v++
\t--a?.v
\ta?.me().v++
\tl?[1]++
\t(a?.v)++
\tvar/r = a?.v++
\t*a?.v = 1
\tr = *a?.v
\tr = *(a?.v)
\tdel *a?.v
\tfor (*a?.v in l)
\t\tr = 1
\tfor (var/i = 0; i < 1; a?.v++)
\t\tr = i
\tr = *-++a?.v
\tr = a?:v++
\treturn r
/proc/safe(datum/box/a, list/l)
\ta?.v += 1
\ta?.v = 1
\tvar/r = a?.v
\tr = -a?.v
\tr = !a?.v
\tr = *-a?.v
\tr = *!a?.o.v
\tdel a?.v
\tfor (a?.v in l)
\t\tr = 1
\ta.v++
\tr = *a.v
\tl[a?.v]++
\t(a?.o).v++
\treturn r
";
    let run = |byond: ByondVersion| {
        let ctx = dreammaker::Context::default();
        byond.read_as(&ctx);
        let pp = dreammaker::Preprocessor::from_buffer(&ctx, "hangs.dm".into(), src);
        let mut parser = dreammaker::Parser::new(&ctx, pp);
        parser.enable_procs();
        let tree = parser.parse_object_tree();
        assert!(ctx.errors().is_empty(), "{:?}", ctx.errors());
        let mut snapshot = Snapshot::from_tree(ctx, tree);
        snapshot.set_byond(byond);
        snapshot.known_bugs()
    };
    let on_1691 = run(ByondVersion::new(516, 1691));
    assert!(on_1691.not_checked.is_empty(), "{:?}", on_1691.not_checked);
    assert!(
        on_1691.bugs.iter().all(|b| !b.text.contains("dmasm")),
        "{:?}",
        on_1691.bugs
    );
    let hang_bugs: Vec<_> = on_1691
        .bugs
        .iter()
        .filter(|b| b.id == Id::ByondSafeChainUnaryHang)
        .map(|b| (b.proc.to_string(), b.line.unwrap()))
        .collect();
    assert_eq!(
        hang_bugs,
        [
            ("/hangs".to_owned(), 7),
            ("/hangs".to_owned(), 8),
            ("/hangs".to_owned(), 9),
            ("/hangs".to_owned(), 10),
            ("/hangs".to_owned(), 11),
            ("/hangs".to_owned(), 12),
            ("/hangs".to_owned(), 13),
            ("/hangs".to_owned(), 14),
            ("/hangs".to_owned(), 15),
            ("/hangs".to_owned(), 16),
            ("/hangs".to_owned(), 17),
            ("/hangs".to_owned(), 19),
            ("/hangs".to_owned(), 21),
            ("/hangs".to_owned(), 22),
        ]
    );
    for byond in [
        ByondVersion::new(516, 1690),
        ByondVersion::new(516, 1692),
        ByondVersion::new(516, 1693),
        ByondVersion::new(515, 1691),
    ] {
        let found = run(byond);
        assert!(
            found.not_checked.is_empty(),
            "{byond}: {:?}",
            found.not_checked
        );
        let hangs: Vec<_> = found
            .bugs
            .iter()
            .filter(|b| b.id == Id::ByondSafeChainUnaryHang)
            .collect();
        assert!(hangs.is_empty(), "{byond}: {:?}", hangs);
    }
}

#[test]
fn safe_logical_write_warning_stops_from_516_1691() {
    let has_logical_write = |byond: ByondVersion| {
        checked(byond)
            .bugs
            .iter()
            .any(|b| b.id == Id::ByondSafeLogicalWrite)
    };
    assert!(has_logical_write(ByondVersion::new(516, 1690)));
    assert!(!has_logical_write(ByondVersion::new(516, 1691)));
    assert!(!has_logical_write(ByondVersion::new(516, 1692)));
    assert!(!has_logical_write(ByondVersion::new(516, 1693)));
}

#[test]
fn build_1690_warnings_are_scoped_to_major_516() {
    let src = "\
/datum/n/proc/operator++(a)
\treturn src
/proc/looped(list/l)
\touter:
\t\tfor (var/x in l)
\t\t\tcontinue outer
";
    let run = |byond: ByondVersion| {
        let ctx = dreammaker::Context::default();
        byond.read_as(&ctx);
        let pp = dreammaker::Preprocessor::from_buffer(&ctx, "major.dm".into(), src);
        let mut parser = dreammaker::Parser::new(&ctx, pp);
        parser.enable_procs();
        let tree = parser.parse_object_tree();
        assert!(ctx.errors().is_empty(), "{:?}", ctx.errors());
        let mut snapshot = Snapshot::from_tree(ctx, tree);
        snapshot.set_byond(byond);
        snapshot.known_bugs().bugs
    };
    let on_516 = run(ByondVersion::new(516, 1690));
    assert!(on_516.iter().any(|b| {
        b.id == Id::ByondLabeledContinueRejected && b.text.contains("to a `for` loop")
    }));
    assert!(on_516
        .iter()
        .any(|b| b.id == Id::ByondIncrementOperator && b.text.contains("invalid value")));
    let on_515 = run(ByondVersion::new(515, 1690));
    assert!(
        !on_515
            .iter()
            .any(|b| b.id == Id::ByondLabeledContinueRejected),
        "{:?}",
        on_515
    );
    assert!(
        !on_515
            .iter()
            .any(|b| b.id == Id::ByondIncrementOperator && b.text.contains("invalid value")),
        "{:?}",
        on_515
    );
}

#[test]
fn labeled_while_continue_warnings_follow_516_1692_shape_rules() {
    let src = "\
/proc/sole_for(x)
\touter:
\t\twhile (x > 0)
\t\t\tfor (var/i in 1 to 2)
\t\t\t\tx--
\t\t\t\tif (x)
\t\t\t\t\tcontinue outer
/proc/with_sibling(x, flag, list/l)
\touter:
\t\twhile (x > 0)
\t\t\tx--
\t\t\tif (flag)
\t\t\t\tfor (var/v in l)
\t\t\t\t\tcontinue outer
\t\t\tbreak
";
    let rejected_procs = |byond: ByondVersion| -> Vec<String> {
        let ctx = dreammaker::Context::default();
        byond.read_as(&ctx);
        let pp = dreammaker::Preprocessor::from_buffer(&ctx, "loops.dm".into(), src);
        let mut parser = dreammaker::Parser::new(&ctx, pp);
        parser.enable_procs();
        let tree = parser.parse_object_tree();
        assert!(ctx.errors().is_empty(), "{:?}", ctx.errors());
        let mut snapshot = Snapshot::from_tree(ctx, tree);
        snapshot.set_byond(byond);
        let found = snapshot.known_bugs();
        assert!(
            found.not_checked.is_empty(),
            "{byond}: {:?}",
            found.not_checked
        );
        assert!(
            found.bugs.iter().all(|b| !b.text.contains("dmasm")),
            "{byond}: {:?}",
            found.bugs
        );
        found
            .bugs
            .into_iter()
            .filter(|b| b.id == Id::ByondLabeledContinueRejected)
            .map(|b| b.proc.to_string())
            .collect()
    };

    for byond in [
        ByondVersion::new(515, 1647),
        ByondVersion::new(515, 1692),
        ByondVersion::new(516, 1689),
        ByondVersion::new(516, 1693),
        ByondVersion::new(517, 1692),
    ] {
        assert!(rejected_procs(byond).is_empty(), "{}", byond);
    }
    for build in [1690, 1691] {
        assert_eq!(
            rejected_procs(ByondVersion::new(516, build)),
            ["/sole_for", "/with_sibling"]
        );
    }
    assert_eq!(
        rejected_procs(ByondVersion::new(516, 1692)),
        ["/with_sibling"]
    );
}

#[track_caller]
fn check_source_bugs(file: &str, src: &str, byond: ByondVersion) -> Vec<KnownBug> {
    let ctx = dreammaker::Context::default();
    byond.read_as(&ctx);
    let pp = dreammaker::Preprocessor::from_buffer(&ctx, file.into(), src);
    let mut parser = dreammaker::Parser::new(&ctx, pp);
    parser.enable_procs();
    let tree = parser.parse_object_tree();
    assert!(ctx.errors().is_empty(), "{byond}: {:?}", ctx.errors());
    let mut snapshot = Snapshot::from_tree(ctx, tree);
    snapshot.set_byond(byond);
    let found = snapshot.known_bugs();
    assert!(
        found.not_checked.is_empty(),
        "{byond}: {:?}",
        found.not_checked
    );
    assert!(
        found.bugs.iter().all(|b| !b.text.contains("dmasm")),
        "{byond}: {:?}",
        found.bugs
    );
    found.bugs
}

#[test]
fn builtin_logical_assignment_receiver_warns_only_on_516_1692() {
    let src = "\
/atom/box
\tvar/val
/proc/cached_atom(atom/box/p, atom/box/b)
\tp.name = \"\"
\tp.name ||= b.val
/proc/cached_world(atom/box/b)
\tworld.name = \"\"
\tworld.name &&= b.val
/proc/fresh_atom(atom/box/p, atom/box/b)
\tp.name ||= b.val
";

    let on_1692 = check_source_bugs("builtin_logical.dm", src, ByondVersion::new(516, 1692));
    let warned_procs: Vec<_> = on_1692.iter().map(|b| (b.id, b.proc.to_string())).collect();
    assert_eq!(
        warned_procs,
        [
            (
                Id::ByondLogicalAssignmentReceiver,
                "/cached_atom".to_owned()
            ),
            (
                Id::ByondLogicalAssignmentReceiver,
                "/cached_world".to_owned()
            ),
        ]
    );
    assert!(
        on_1692.iter().all(|b| b.text.contains("on 516.1692")),
        "{:?}",
        on_1692
    );

    for byond in [
        ByondVersion::new(515, 1647),
        ByondVersion::new(516, 1690),
        ByondVersion::new(516, 1691),
        ByondVersion::new(516, 1693),
    ] {
        let bugs = check_source_bugs("builtin_logical.dm", src, byond);
        assert!(bugs.is_empty(), "{byond}: {:?}", bugs);
    }
}

#[test]
fn safe_deref_receiver_warns_only_on_516_1692() {
    let src = "\
/datum/box
\tvar/p
\tvar/x
/proc/deref_set(datum/box/a, datum/box/b)
\t*a?.p = b.x
/proc/deref_add(datum/box/a, datum/box/b)
\t*a?.p += b.x
/proc/deref_into(datum/box/a, datum/box/b)
\t*a?.p := b.x
/proc/deref_nested(datum/box/a, datum/box/b)
\t*(*a?.p) = b.x
/proc/deref_lit(datum/box/a)
\t*a?.p = 1
";
    let run = |byond: ByondVersion| {
        check_source_bugs("safe_deref.dm", src, byond)
            .into_iter()
            .filter(|b| b.id == Id::ByondSafeChainReceiver)
            .collect::<Vec<_>>()
    };

    let on_1692 = run(ByondVersion::new(516, 1692));
    let warned_procs: Vec<_> = on_1692.iter().map(|b| b.proc.to_string()).collect();
    assert_eq!(
        warned_procs,
        ["/deref_set", "/deref_add", "/deref_into", "/deref_nested"]
    );
    assert!(
        on_1692.iter().all(|b| b.text.contains("on 516.1692")),
        "{:?}",
        on_1692
    );

    for byond in [ByondVersion::new(516, 1691), ByondVersion::new(516, 1693)] {
        let bugs = run(byond);
        assert!(bugs.is_empty(), "{byond}: {:?}", bugs);
    }
}

#[test]
fn cached_assignment_result_warns_only_for_value_chains_across_builds() {
    let src = "\
/datum/node
\tvar/list/datum/node/items
\tvar/datum/node/child
\tvar/x = 0
/proc/warned_add(datum/node/a)
\treturn (a.items[1].child.x += 7)
/proc/warned_assign_into(datum/node/a)
\treturn (a.items[1].child.x := 7)
/proc/standalone(datum/node/a)
\ta.items[1].child.x += 7
/proc/direct_value(datum/node/a)
\treturn (a.child.x += 7)
";
    for byond in [
        ByondVersion::new(515, 1637),
        ByondVersion::new(516, 1691),
        ByondVersion::new(516, 1692),
        ByondVersion::new(516, 1693),
    ] {
        let ctx = dreammaker::Context::default();
        byond.read_as(&ctx);
        let pp = dreammaker::Preprocessor::from_buffer(&ctx, "cached_assign.dm".into(), src);
        let mut parser = dreammaker::Parser::new(&ctx, pp);
        parser.enable_procs();
        let tree = parser.parse_object_tree();
        assert!(ctx.errors().is_empty(), "{byond}: {:?}", ctx.errors());
        let mut snapshot = Snapshot::from_tree(ctx, tree);
        snapshot.set_byond(byond);
        let found = snapshot.known_bugs();
        assert!(
            found.not_checked.is_empty(),
            "{byond}: {:?}",
            found.not_checked
        );
        assert!(
            found.bugs.iter().all(|b| !b.text.contains("dmasm")),
            "{byond}: {:?}",
            found.bugs
        );
        let bugs: Vec<_> = found
            .bugs
            .iter()
            .map(|b| (b.id, b.file.as_str(), b.line, b.proc.to_string()))
            .collect();
        assert_eq!(
            bugs,
            [
                (
                    Id::ByondCachedAssignmentResult,
                    "cached_assign.dm",
                    Some(6),
                    "/warned_add".to_owned(),
                ),
                (
                    Id::ByondCachedAssignmentResult,
                    "cached_assign.dm",
                    Some(8),
                    "/warned_assign_into".to_owned(),
                ),
            ],
            "{byond}"
        );
    }
}
