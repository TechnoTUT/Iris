/* System services of the target: no serial port, only the memory log. */
#ifndef TOPPERS_TARGET_SYSSVC_H
#define TOPPERS_TARGET_SYSSVC_H

#include "cv1800b_duo.h"

extern void target_fput_log(char c);

#define TNUM_PORT  1

#include "core_syssvc.h"

#endif /* TOPPERS_TARGET_SYSSVC_H */
