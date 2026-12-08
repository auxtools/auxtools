// Guards: field access on `static` and `const` locals named before their declaration (untyped `.`, typed `.`, and `:`)
// Known: /proc/k01  DreamMaker emits malformed bytecode (`SetVar` with an empty field and no `End`) for `.` writes on an untyped later static, whereas dmasm writes the static's field
// Known: /proc/k02  DreamMaker emits no code (only `End`) for returning a `.` field of an untyped later static, whereas dmasm reads and returns the static's field
// Known: /proc/k03  DreamMaker emits `PushVal null` when reading a `.` field of an untyped later static into an assignment, whereas dmasm reads the static's field
// Known: /proc/k04  DreamMaker emits no code (only `End`) for returning a `.` field of an untyped later `const` local, whereas dmasm reads and returns the local's field
// Known: /proc/k09  DreamMaker emits malformed bytecode (`CallPath 0` with no object) for a `.` call on an untyped later static, whereas dmasm calls the proc on the static
// Known: /proc/k10  DreamMaker emits malformed bytecode (`CallPath 0` with no object, crashing DreamDaemon) when returning a `.` call on an untyped later static, whereas dmasm calls the proc on the static and returns its result
/datum/w
	var/x = 7
/proc/k01()
	S01.x = 1
	var/static/S01
/proc/k02()
	return S02.x
	var/static/S02
/proc/k03(datum/w/D)
	D.x = S03.x
	var/static/S03
/proc/k04()
	return K04.x
	var/const/K04 = 3
/proc/k05()
	S05.x = 1
	var/static/datum/w/S05
/proc/k06()
	return S06.x
	var/static/datum/w/S06
/proc/k07()
	S07:x = 1
	var/static/S07
/proc/k08()
	return S08:x
	var/static/S08
/datum/w/proc/f()
	return 1
/proc/k09()
	S09.f()
	var/static/S09
/proc/k10()
	return S10.f()
	var/static/S10
