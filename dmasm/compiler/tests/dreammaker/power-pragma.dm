// Guards: the power pragma toggles square and reciprocal shortcuts with macro expansion across off and on transitions while leaving multiplication and constant folding alone
// Builds: 516.1690-
#define SQUARE(x) x ** 2
#define OPT optimize
#define POWER **
#define MODE(x) x
#define OFF off
#define ON on
/proc/powers(x)
	var/y = SQUARE(x)
#pragma OPT POWER MODE(OFF)
	return list(y, SQUARE(x), x ** -1, x * x, 2 ** 2, 0 ** -1)
#pragma OPT POWER MODE(ON)
/proc/later(x)
	var/a = SQUARE(x)
	var/b = x ** -1
#pragma optimize POWER MODE(OFF)
	var/c = SQUARE(x)
	var/d = x ** -1
#pragma optimize ** on
	return list(a, b, c, d, SQUARE(x), x ** -1)
/proc/size(icon/i)
	return i.Size()
