// Guards: writes through a safe index to a static list reached with `.` (`=`, `++`, `+=`, `||=`, a value form, and after `?.`)
// Known -516.1672: /proc/i06  before 516.1673 DreamMaker leaves out the null tests of `a?.b ||= v` and `&&=`; dmasm keeps them
/datum/w
	var/static/list/sl
	var/datum/w/o
/proc/i01(datum/w/a)
	a.sl?[1] = 1
#if DM_VERSION != 516 || DM_BUILD != 1691
/proc/i02(datum/w/a)
	a.sl?[1]++
#endif
/proc/i03(datum/w/a)
	a?.sl?[1] = 1
/proc/i04(datum/w/a)
	a.sl?[1] += 1
/proc/i05(datum/w/a)
	return (a.o.sl?[1] = 2)
/proc/i06(datum/w/a)
	a.sl?[1] ||= 2
