// Guards: line breaks after `[` or before `]` in a list index inside a string embed, followed by a line indented at least as far, or inside parentheses or brackets
/proc/f()
	return 1
/proc/t01(list/l)
	var/x = "[l[
	1]]"
	return x
/proc/t02(list/l)
	var/x = "a[l[1
	]]b"
	return x
/proc/t03(list/l)
	if ("[l[
	1]]")
		return 1
	return 2
/proc/t04(list/l)
	var/x = "[l[
	1]][l[
	1]]"
	return x
/proc/t05(list/l)
	var/x = "[l[
	l[
	1]]]"
	return x
/proc/t06(list/l)
	var/x = {"[l[
	f()]]"}
	return x
/proc/t07(list/l)
	if (l)
		world.log << "[l[
		1]]"
		return 1
/proc/t08(list/l)
	return length("[l[
	1]]")
/proc/t09(list/l)
	if (l)
		return length("[l[
		1]]")
	return 2
/proc/t10(list/l, list/m)
	return m["[l[
	1]]"]
/proc/t11(list/l, list/m)
	return m["x[ "[l[
	1]]" ]y"]
/proc/t12(list/l)
	return "[max(1,
		l[1])]"
/proc/t13(list/l)
	if (l)
		world.log << "[l[
		1]]" + "x"
	return 2
/proc/t14(list/l)
	if (l)
		world.log << "[l[
		1]]";
	return 2
/proc/t15(list/l)
	if (l)
		world.log << "[l[
		1]]"[1]
	return 2
/proc/t16(list/l)
	if (l) {
		world.log << "[l[
		1]]"
	}
	return 2
/proc/t17(list/l) {
	world.log << "[l[
	1]]"
}
#define SHOW_ITEM(x, y) world.log << "[x[y]]"
/proc/t18(list/l)
	if (l)
		SHOW_ITEM(l,
		1)
	return 2
